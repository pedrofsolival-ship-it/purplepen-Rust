//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/MainWindow.axaml
//! ViewModel Rust: MainWindowViewModel
//! Ligacoes sem correspondencia (72):
//!   - L161 NativeMenuItem IsVisible=IsVisibleSetPrintAreaThisPart -> is_visible_set_print_area_this_part (nao encontrado)
//!   - L185 NativeMenuItem IsVisible=CanCancelMode -> can_cancel_mode (nao encontrado)
//!   - L189 NativeMenuItem IsVisible=CanClearSelection -> can_clear_selection (nao encontrado)
//!   - L243 NativeMenuItem IsChecked=Zoom50Checked -> zoom50_checked (nao encontrado)
//!   - L246 NativeMenuItem IsChecked=Zoom100Checked -> zoom100_checked (nao encontrado)
//!   - L249 NativeMenuItem IsChecked=Zoom150Checked -> zoom150_checked (nao encontrado)
//!   - L252 NativeMenuItem IsChecked=Zoom200Checked -> zoom200_checked (nao encontrado)
//!   - L255 NativeMenuItem IsChecked=Zoom300Checked -> zoom300_checked (nao encontrado)
//!   - L258 NativeMenuItem IsChecked=Zoom500Checked -> zoom500_checked (nao encontrado)
//!   - L261 NativeMenuItem IsChecked=Zoom1000Checked -> zoom1000_checked (nao encontrado)
//!   - L271 NativeMenuItem IsChecked=IntensityVeryLowChecked -> intensity_very_low_checked (nao encontrado)
//!   - L274 NativeMenuItem IsChecked=IntensityLowChecked -> intensity_low_checked (nao encontrado)
//!   - L277 NativeMenuItem IsChecked=IntensityMediumChecked -> intensity_medium_checked (nao encontrado)
//!   - L280 NativeMenuItem IsChecked=IntensityHighChecked -> intensity_high_checked (nao encontrado)
//!   - L283 NativeMenuItem IsChecked=IntensityFullChecked -> intensity_full_checked (nao encontrado)
//!   - L291 NativeMenuItem IsChecked=ThemeLightChecked -> theme_light_checked (nao encontrado)
//!   - L294 NativeMenuItem IsChecked=ThemeDarkChecked -> theme_dark_checked (nao encontrado)
//!   - L297 NativeMenuItem IsChecked=ThemeSystemChecked -> theme_system_checked (nao encontrado)
//!   - L305 NativeMenuItem IsChecked=QualityUltraChecked -> quality_ultra_checked (nao encontrado)
//!   - L308 NativeMenuItem IsChecked=QualityHighChecked -> quality_high_checked (nao encontrado)
//!   - L311 NativeMenuItem IsChecked=QualityMediumChecked -> quality_medium_checked (nao encontrado)
//!   - L314 NativeMenuItem IsChecked=QualityLowChecked -> quality_low_checked (nao encontrado)
//!   - L317 NativeMenuItem IsChecked=QualityMinimumChecked -> quality_minimum_checked (nao encontrado)
//!   - L323 NativeMenuItem IsChecked=ShowPrintArea -> show_print_area (nao encontrado)
//!   - L326 NativeMenuItem IsChecked=ShowToolTips -> show_tool_tips (nao encontrado)
//!   - L332 NativeMenuItem IsChecked=ViewAllControlsChecked -> view_all_controls_checked (nao encontrado)
//!   - L338 NativeMenuItem IsVisible=IsVisibleClearOtherCourses -> is_visible_clear_other_courses (nao encontrado)
//!   - L380 NativeMenuItem IsVisible=!AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
//!   - L384 NativeMenuItem IsVisible=AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
//!   - L388 NativeMenuItem IsVisible=IsVisibleDangerousArea -> is_visible_dangerous_area (nao encontrado)
//!   - L435 NativeMenuItem IsChecked=DescriptionStd2004Checked -> description_std2004_checked (nao encontrado)
//!   - L435 NativeMenuItem Command=SetDescriptionStd2004Command -> set_description_std2004 (nao encontrado)
//!   - L438 NativeMenuItem IsChecked=DescriptionStd2018Checked -> description_std2018_checked (nao encontrado)
//!   - L438 NativeMenuItem Command=SetDescriptionStd2018Command -> set_description_std2018 (nao encontrado)
//!   - L442 NativeMenuItem IsChecked=MapStd2000Checked -> map_std2000_checked (nao encontrado)
//!   - L442 NativeMenuItem Command=SetMapStd2000Command -> set_map_std2000 (nao encontrado)
//!   - L445 NativeMenuItem IsChecked=MapStd2017Checked -> map_std2017_checked (nao encontrado)
//!   - L445 NativeMenuItem Command=SetMapStd2017Command -> set_map_std2017 (nao encontrado)
//!   - L448 NativeMenuItem IsChecked=MapStdSpr2019Checked -> map_std_spr2019_checked (nao encontrado)
//!   - L448 NativeMenuItem Command=SetMapStdSpr2019Command -> set_map_std_spr2019 (nao encontrado)
//!   - L492 NativeMenuItem Icon=CanAddBend -> can_add_bend (nao encontrado)
//!   - L500 NativeMenuItem Icon=CanAddGap -> can_add_gap (nao encontrado)
//!   - L517 NativeMenuItem IsEnabled=CanSetLegFlagging -> can_set_leg_flagging (nao encontrado)
//!   - L520 NativeMenuItem IsChecked=NoFlaggingChecked -> no_flagging_checked (nao encontrado)
//!   - L523 NativeMenuItem IsChecked=EntireFlaggingChecked -> entire_flagging_checked (nao encontrado)
//!   - L526 NativeMenuItem IsChecked=BeginFlaggingChecked -> begin_flagging_checked (nao encontrado)
//!   - L529 NativeMenuItem IsChecked=EndFlaggingChecked -> end_flagging_checked (nao encontrado)
//!   - L566 NativeMenuItem IsVisible=IsVisibleTranslatedWebSite -> is_visible_translated_web_site (nao encontrado)
//!   - L577 NativeMenuItem IsChecked=SendStatisticsChecked -> send_statistics_checked (nao encontrado)
//!   - L587 NativeMenuItem IsVisible=ShowHiddenHelpMenus -> show_hidden_help_menus (nao encontrado)
//!   - L597 NativeMenuItem IsVisible=ShowHiddenHelpMenus -> show_hidden_help_menus (nao encontrado)
//!   - L636 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
//!   - L637 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
//!   - L652 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
//!   - L653 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
//!   - L669 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
//!   - L670 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
//!   - L685 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
//!   - L686 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
//!   - L702 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
//!   - L703 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
//!   - L755 Menu IsEnabled=CanAddMapExchangeAny -> can_add_map_exchange_any (nao encontrado)
//!   - L827 MenuItem IsVisible=!AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
//!   - L834 MenuItem IsVisible=AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
//!   - L841 MenuItem IsVisible=IsVisibleDangerousArea -> is_visible_dangerous_area (nao encontrado)
//!   - L930 Image Source=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
//!   - L942 Image Source=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
//!   - L1041 DescriptionViewer DataContext=DescriptionViewerViewModel -> description_viewer_view_model (nao encontrado)
//!   - L1075 DistanceClimbPanel DataContext=DistanceClimbViewModel -> distance_climb_view_model (nao encontrado)
//!   - L1137 CoursePartBanner DataContext=CoursePartBannerViewModel -> course_part_banner_view_model (nao encontrado)
//!   - L1149 MapViewer MapDisplay=MapDisplay -> map_display (nao encontrado)
//!   - L1149 MapViewer RenderScale=MapRenderScale -> map_render_scale (nao encontrado)
//! Handlers de code-behind (0):
//! Elementos sem equivalente automatico: NativeMenuBar, PathIcon, TabStrip, resx:CoursePartBanner, resx:MapViewer, views:DescriptionViewer, views:DistanceClimbPanel, views:SelectionPanel

use pp_app_core::main_window_commands::MainWindowViewModel;

/// Chave do titulo no `UIText.resx`: (literal).
pub const TITULO: &str = "{Binding WindowTitle}";

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut MainWindowViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // NativeMenu: desenhado como barra de menus egui
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("_File" /* MainFrame_fileMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                if ui.button("_New Event..." /* MainFrame_newEventMenu_Text */).clicked() { vm.new_event(); }
                // atalho: {OnPlatform Default='Ctrl+O', macOS='Cmd+O'}
                if ui.button("_Open..." /* MainFrame_openMenu_Text */).clicked() { vm.file_open_purple_pen_file(); }
                ui.separator();
                // atalho: {OnPlatform Default='Ctrl+S', macOS='Cmd+S'}
                if ui.button("_Save" /* MainFrame_saveMenu_Text */).clicked() { vm.save(); }
                if ui.button("Save _As..." /* MainFrame_saveAsMenu_Text */).clicked() { vm.save_as(); }
                ui.separator();
                if ui.button((vm.create_ocad_files_command_name).to_string()).clicked() { vm.create_ocad_files(); }
                if ui.button("Create Ima_ge Files..." /* MainFrame_createImageFilesMenu_Text */).clicked() { vm.create_image_files(); }
                ui.menu_button("Create P_DFs" /* MainFrame_createPDFsMenu_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        if ui.button("_Descriptions..." /* MainFrame_createDescriptionPdfMenu_Text */).clicked() { vm.create_description_pdf(); }
                        if ui.button("Pu_nch Cards..." /* MainFrame_createPunchcardPdfMenu_Text */).clicked() { vm.create_punchcard_pdf(); }
                        if ui.button("_Courses..." /* MainFrame_createCoursePdfMenu_Text */).clicked() { vm.create_course_pdf(); }
                    });
                });
                ui.menu_button("Create Route Review Files" /* MainFrame_createRouteReviewFilesToolStripMenuItem_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        if ui.button("Create RouteGadget Files..." /* MainFrame_createRouteGadgetFilesMenu_Text */).clicked() { vm.create_route_gadget_files(); }
                    });
                });
                if ui.button("Create Data _Interchange File (IOF XML)..." /* MainFrame_createXmlMenu_Text */).clicked() { vm.create_xml(); }
                if ui.button("Create G_PX File..." /* MainFrame_createGPXFileMenu_Text */).clicked() { vm.create_gpx(); }
                if ui.button("Create _KML File..." /* MainFrame_createKMLFileMenu_Text */).clicked() { vm.create_kml_files(); }
                if ui.button("Create _Terrain Model Files..." /* MainFrame_exportTerrainModelMenu_Text */).clicked() { vm.export_terrain_model(); }
                ui.separator();
                // atalho: {OnPlatform Default='Ctrl+P', macOS='Cmd+P'}
                if ui.button("_Print Descriptions..." /* MainFrame_printDescriptionsMenu_Text */).clicked() { vm.print_descriptions(); }
                if ui.button("Print Pu_nch Cards..." /* MainFrame_printPunchCardsMenu_Text */).clicked() { vm.print_punch_cards(); }
                if ui.button("Print _Courses..." /* MainFrame_printCoursesMenu_Text */).clicked() { vm.print_courses(); }
                ui.menu_button("Set Print A_rea" /* MainFrame_setPrintAreaMenu_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        if true /* TODO C#: IsVisibleSetPrintAreaThisPart */ {
                            if ui.button("This _Part Only" /* MainFrame_printAreaThisPartMenu_Text */).clicked() { vm.set_print_area_this_part(); }
                        }
                        if ui.button("_This Course" /* MainFrame_printAreaThisCourseMenu_Text */).clicked() { vm.set_print_area_this_course(); }
                        if ui.button("_All Courses" /* MainFrame_printAreaAllCoursesMenu_Text */).clicked() { vm.set_print_area_all_courses(); }
                    });
                });
                if vm.is_not_mac_os() {
                    ui.separator();
                }
                if vm.is_not_mac_os() {
                    if ui.button("Program _Language..." /* MainFrame_programLanguageMenu_Text */).clicked() { vm.show_switch_language_dialog(); }
                }
                if vm.is_not_mac_os() {
                    ui.separator();
                }
                if vm.is_not_mac_os() {
                    if ui.button("E_xit" /* MainFrame_exitMenu_Text */).clicked() { vm.exit(); }
                }
            });
        });
        ui.menu_button("_Edit" /* MainFrame_editMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                if true /* TODO C#: CanCancelMode */ {
                    // atalho: {OnPlatform Default='Escape', macOS={x:Null}}
                    if ui.button("Ca_ncel Operation" /* MiscText_CancelOperationWithShortcut */).clicked() { vm.cancel(); }
                }
                if true /* TODO C#: CanClearSelection */ {
                    // atalho: {OnPlatform Default='Escape', macOS={x:Null}}
                    if ui.button("_Clear Selection" /* MiscText_ClearSelectionWithShortcut */).clicked() { vm.clear_selection(); }
                }
                ui.separator();
                // atalho: {OnPlatform Default='Ctrl+Z', macOS='Cmd+Z'}
                if ui.button((vm.undo_command_name).to_string()).clicked() { vm.undo(); }
                // atalho: {OnPlatform Default='Ctrl+Y', macOS='Cmd+Y'}
                if ui.button((vm.redo_command_name).to_string()).clicked() { vm.redo(); }
                ui.separator();
                // atalho: {OnPlatform Default='Delete', macOS={x:Null}}
                if ui.button("_Delete" /* MainFrame_deleteMenu_Text */).clicked() { vm.delete_selection(); }
            });
        });
        ui.menu_button("_View" /* MainFrame_viewMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                // atalho: F2
                if ui.button("Entire _Course" /* MainFrame_entireCourseMenu_Text */).clicked() { vm.view_entire_course(); }
                // atalho: F3
                if ui.button("Entire _Map" /* MainFrame_entireMapMenu_Text */).clicked() { vm.view_entire_map(); }
                ui.menu_button("_Zoom" /* MainFrame_zoomMenu_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        // ToggleType=CheckBox
                        if ui.button("50%" /* MainFrame_zoom50Menu_Text */).clicked() { vm.set_zoom(/* CommandParameter={Binding Source=0.5, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("100%" /* MainFrame_zoom100Menu_Text */).clicked() { vm.set_zoom(/* CommandParameter={Binding Source=1, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("150%" /* MainFrame_zoom150Menu_Text */).clicked() { vm.set_zoom(/* CommandParameter={Binding Source=1.5, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("200%" /* MainFrame_zoom200Menu_Text */).clicked() { vm.set_zoom(/* CommandParameter={Binding Source=2, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("300%" /* MainFrame_zoom300Menu_Text */).clicked() { vm.set_zoom(/* CommandParameter={Binding Source=3, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("500%" /* MainFrame_zoom500Menu_Text */).clicked() { vm.set_zoom(/* CommandParameter={Binding Source=5, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("1000%" /* MainFrame_zoom1000Menu_Text */).clicked() { vm.set_zoom(/* CommandParameter={Binding Source=10, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                    });
                });
                ui.separator();
                ui.menu_button("Map _Intensity" /* MainFrame_mapIntensityMenu_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        // ToggleType=CheckBox
                        if ui.button("_Very Low" /* MainFrame_veryLowIntensityMenu_Text */).clicked() { vm.set_map_intensity(/* CommandParameter={Binding Source=0.4, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("_Low" /* MainFrame_lowIntensityMenu_Text */).clicked() { vm.set_map_intensity(/* CommandParameter={Binding Source=0.55, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("_Medium" /* MainFrame_mediumIntensityMenu_Text */).clicked() { vm.set_map_intensity(/* CommandParameter={Binding Source=0.7, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("_High" /* MainFrame_highIntensityMenu_Text */).clicked() { vm.set_map_intensity(/* CommandParameter={Binding Source=0.85, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                        // ToggleType=CheckBox
                        if ui.button("_Full" /* MainFrame_fullIntensityMenu_Text */).clicked() { vm.set_map_intensity(/* CommandParameter={Binding Source=1, Converter={x:Static avutil:StringToDoubleConverter.Instance}} */); }
                    });
                });
                ui.menu_button("_Theme" /* MainFrame_themeMenu_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        // ToggleType=CheckBox
                        if ui.button("_Light" /* MainFrame_themeLightMenu_Text */).clicked() { vm.set_theme_mode(/* CommandParameter=Light */); }
                        // ToggleType=CheckBox
                        if ui.button("_Dark" /* MainFrame_themeDarkMenu_Text */).clicked() { vm.set_theme_mode(/* CommandParameter=Dark */); }
                        // ToggleType=CheckBox
                        if ui.button("_System (follow Windows)" /* MainFrame_themeSystemMenu_Text */).clicked() { vm.set_theme_mode(/* CommandParameter=System */); }
                    });
                });
                ui.menu_button("Map _Quality" /* MainFrame_mapQualityMenu_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        // ToggleType=CheckBox
                        if ui.button("Ultra" /* MainFrame_ultraQualityMenu_Text */).clicked() { vm.set_map_quality(/* CommandParameter=Ultra */); }
                        // ToggleType=CheckBox
                        if ui.button("High" /* MainFrame_highQualityMenu_Text */).clicked() { vm.set_map_quality(/* CommandParameter=High */); }
                        // ToggleType=CheckBox
                        if ui.button("Medium" /* MainFrame_mediumQualityMenu_Text */).clicked() { vm.set_map_quality(/* CommandParameter=Medium */); }
                        // ToggleType=CheckBox
                        if ui.button("Low" /* MainFrame_normalQualityMenu_Text */).clicked() { vm.set_map_quality(/* CommandParameter=Low */); }
                        // ToggleType=CheckBox
                        if ui.button("Minimum" /* MainFrame_minimumQualityMenu_Text */).clicked() { vm.set_map_quality(/* CommandParameter=Minimum */); }
                    });
                });
                // ToggleType=CheckBox
                if ui.button("Show P_rint Area" /* MainFrame_showPrintAreaMenu_Text */).clicked() { vm.toggle_show_print_area(); }
                // ToggleType=CheckBox
                if ui.button("Show _Popup Information" /* MainFrame_showPopupsMenu_Text */).clicked() { vm.toggle_show_popups(); }
                ui.separator();
                // atalho: F4
                // ToggleType=CheckBox
                if ui.button("_All Controls" /* MainFrame_allControlsMenu_Text */).clicked() { vm.toggle_all_controls(); }
                // atalho: F5
                if ui.button("Other Courses..." /* MainFrame_otherCoursesMenu_Text */).clicked() { vm.show_other_courses(); }
                if true /* TODO C#: IsVisibleClearOtherCourses */ {
                    // atalho: Shift+F5
                    if ui.button("Clear Other Courses" /* MainFrame_clearOtherCoursesMenu_Text */).clicked() { vm.clear_other_courses(); }
                }
            });
        });
        ui.menu_button("_Add" /* MainFrame_addMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                if ui.button("_Start" /* MainFrame_addStartMenu_Text */).clicked() { vm.add_start(); }
                // atalho: {OnPlatform Default='Ctrl+A', macOS='Cmd+A'}
                if ui.button("_Control" /* MainFrame_addControlMenu_Text */).clicked() { vm.add_control(); }
                if ui.button("_Finish" /* MainFrame_addFinishMenu_Text */).clicked() { vm.add_finish(); }
                if ui.button("_Descriptions" /* MainFrame_addDescriptionsMenu_Text */).clicked() { vm.add_descriptions(); }
                ui.menu_button("Map Flip/E_xchange" /* MainFrame_addMapExchangeMenu_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        if ui.button("Map _Flip at Control Point" /* MainFrame_addMapFlipMenuItem_Text */).clicked() { vm.add_map_flip_control(); }
                        if ui.button("Map Exchange at _Control Point" /* MainFrame_mapExchangeControlMenuItem_Text */).clicked() { vm.add_map_exchange_control(); }
                        if ui.button("Flagged _Route to Map Exchange" /* MainFrame_mapExchangeSeparateMenuItem_Text */).clicked() { vm.add_map_exchange_separate(); }
                    });
                });
                if ui.button("_Variation..." /* MainFrame_addVariationMenu_Text */).clicked() { vm.add_variation(); }
                if ui.button("Text _Line..." /* MainFrame_addTextLineMenu_Text */).clicked() { vm.add_text_line(); }
                ui.separator();
                if ui.button("Timed Start" /* MainFrame_addMapIssueMenu_Text */).clicked() { vm.add_map_issue(); }
                if ui.button("Mandatory Crossing Point" /* MainFrame_addMandatoryCrossingMenu_Text */).clicked() { vm.add_mandatory_crossing(); }
                if ui.button("Optional Crossing Point" /* MainFrame_addOptCrossingMenu_Text */).clicked() { vm.add_opt_crossing(); }
                if !true /* TODO C#: !AddOutOfBoundsUsesDangerousIcon */ {
                    if ui.button("Out Of Bounds Area" /* MainFrame_addOutOfBoundsMenu_Text */).clicked() { vm.add_out_of_bounds(); }
                }
                if true /* TODO C#: AddOutOfBoundsUsesDangerousIcon */ {
                    if ui.button("Out Of Bounds Area" /* MainFrame_addOutOfBoundsMenu_Text */).clicked() { vm.add_out_of_bounds(); }
                }
                if true /* TODO C#: IsVisibleDangerousArea */ {
                    if ui.button("Dangerous Area" /* MainFrame_addDangerousMenu_Text */).clicked() { vm.add_dangerous(); }
                }
                if ui.button("Temporary Construction" /* MainFrame_addConstructionMenu_Text */).clicked() { vm.add_construction(); }
                if ui.button("Water Location" /* MainFrame_addWaterMenu_Text */).clicked() { vm.add_water(); }
                if ui.button("First Aid Location" /* MainFrame_addFirstAidMenu_Text */).clicked() { vm.add_first_aid(); }
                if ui.button("Forbidden Route Marking" /* MainFrame_addForbiddenMenu_Text */).clicked() { vm.add_forbidden(); }
                if ui.button("Uncrossable Boundary" /* MainFrame_addBoundaryMenu_Text */).clicked() { vm.add_boundary(); }
                if ui.button("Registration Mark" /* MainFrame_addRegMarkMenu_Text */).clicked() { vm.add_reg_mark(); }
                ui.separator();
                if ui.button("White Out Area" /* MainFrame_whiteOutMenu_Text */).clicked() { vm.add_white_out(); }
                if ui.button("Text" /* MainFrame_addTextMenu_Text */).clicked() { vm.add_text(); }
                if ui.button("Image" /* MainFrame_addImageMenu_Text */).clicked() { vm.add_image(); }
                if ui.button("Line" /* MainFrame_addLineMenu_Text */).clicked() { vm.add_line(); }
                if ui.button("Rectangle" /* MainFrame_addRectangleMenu_Text */).clicked() { vm.add_rectangle(); }
                if ui.button("Ellipse" /* MainFrame_addEllipseMenu_Text */).clicked() { vm.add_ellipse(); }
            });
        });
        ui.menu_button("Eve_nt" /* MainFrame_eventMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                if ui.button("_Map File..." /* MainFrame_changeMapFileMenu_Text */).clicked() { vm.change_map_file(); }
                if ui.button("_Terrain Model..." /* MainFrame_terrainSettingsMenu_Text */).clicked() { vm.terrain_settings(); }
                ui.separator();
                if ui.button("Change Control _Codes..." /* MainFrame_changeCodesMenu_Text */).clicked() { vm.change_codes(); }
                if ui.button("Automatic _Numbering..." /* MainFrame_autoNumberingMenu_Text */).clicked() { vm.auto_numbering(); }
                if ui.button("Remove _Unused Controls..." /* MainFrame_removeUnusedControlsMenu_Text */).clicked() { vm.remove_unused_controls(); }
                if ui.button("Mo_ve All Controls..." /* MainFrame_moveAllControlsMenu_Text */).clicked() { vm.move_all_controls(); }
                ui.separator();
                if ui.button("_Punch Patterns..." /* MainFrame_punchPatternsMenu_Text */).clicked() { vm.punch_patterns(); }
                ui.separator();
                ui.menu_button("IOF _Standards" /* MainFrame_iOFStandardsToolStripMenuItem_Text */, |ui| {
                    // NativeMenu: desenhado como barra de menus egui
                    egui::MenuBar::new().ui(ui, |ui| {
                        // ToggleType=CheckBox
                        if ui.button("2004 Description Standard" /* MainFrame_descriptionStd2004Menu_Text */).clicked() { /* TODO C#: Command=SetDescriptionStd2004Command (sem metodo set_description_std2004 no ViewModel Rust) */ }
                        // ToggleType=CheckBox
                        if ui.button("2018/2024 Description Standard" /* MainFrame_descriptionStd2018Menu_Text */).clicked() { /* TODO C#: Command=SetDescriptionStd2018Command (sem metodo set_description_std2018 no ViewModel Rust) */ }
                        ui.separator();
                        // ToggleType=CheckBox
                        if ui.button("ISOM2000 Map Standard" /* MainFrame_mapStd2000Menu_Text */).clicked() { /* TODO C#: Command=SetMapStd2000Command (sem metodo set_map_std2000 no ViewModel Rust) */ }
                        // ToggleType=CheckBox
                        if ui.button("ISOM2017 Map Standard" /* MainFrame_mapStd2017Menu_Text */).clicked() { /* TODO C#: Command=SetMapStd2017Command (sem metodo set_map_std2017 no ViewModel Rust) */ }
                        // ToggleType=CheckBox
                        if ui.button("ISSprOM 2019 Map Standard" /* MainFrame_mapStdSpr2019Menu_Text */).clicked() { /* TODO C#: Command=SetMapStdSpr2019Command (sem metodo set_map_std_spr2019 no ViewModel Rust) */ }
                    });
                });
                if ui.button("Customize _Description Text..." /* MainFrame_customizeDescriptionsMenu_Text */).clicked() { vm.customize_descriptions(); }
                if ui.button("Customize _Appearance..." /* MainFrame_customizeCourseAppearanceMenu_Text */).clicked() { vm.customize_course_appearance(); }
            });
        });
        ui.menu_button("_Course" /* MainFrame_courseMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                if ui.button("_Add Course..." /* MainFrame_addCourseMenu_Text */).clicked() { vm.show_add_course_dialog(); }
                if ui.button("_Delete Course" /* MainFrame_deleteCourseMenu_Text */).clicked() { vm.delete_course(); }
                if ui.button("D_uplicate Course..." /* MainFrame_duplicateCourseMenu_Text */).clicked() { vm.duplicate_course(); }
                if ui.button("_Properties..." /* MainFrame_propertiesMenu_Text */).clicked() { vm.show_course_properties(); }
                ui.separator();
                if ui.button("Course _Order..." /* MainFrame_courseOrderMenu_Text */).clicked() { vm.show_course_order(); }
                if ui.button("Competitor _Load..." /* MainFrame_courseLoadMenu_Text */).clicked() { vm.show_course_load(); }
                ui.separator();
                if ui.button("Relay Team _Variations..." /* MainFrame_courseVariationReportMenu_Text */).clicked() { vm.show_course_variation_report(); }
            });
        });
        ui.menu_button("_Item" /* MainFrame_itemMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                // atalho: {OnPlatform Default='Delete', macOS={x:Null}}
                if ui.button("_Delete" /* MainFrame_deleteItemMenu_Text */).clicked() { vm.delete_selection(); }
                if ui.button("Delete For_k/Loop" /* MainFrame_deleteForkMenu_Text */).clicked() { vm.delete_fork(); }
                ui.separator();
                // atalho: {OnPlatform Default='Ctrl+B', macOS='Cmd+B'}
                if ui.button("Add _Bend" /* MainFrame_addBendMenu_Text */).clicked() { vm.add_bend(); }
                // atalho: {OnPlatform Default='Ctrl+Shift+B', macOS='Cmd+Shift+B'}
                if ui.button("Remove B_end" /* MainFrame_removeBendMenu_Text */).clicked() { vm.remove_bend(); }
                // atalho: {OnPlatform Default='Ctrl+G', macOS='Cmd+G'}
                if ui.button("Add _Gap" /* MainFrame_addGapMenu_Text */).clicked() { vm.add_gap(); }
                // atalho: {OnPlatform Default='Ctrl+Shift+G', macOS='Cmd+Shift+G'}
                if ui.button("Remove Ga_p" /* MainFrame_removeGapMenu_Text */).clicked() { vm.remove_gap(); }
                ui.separator();
                if ui.button("Change _Text..." /* MainFrame_changeTextMenu_Text */).clicked() { vm.change_text(); }
                if ui.button("Change Line _Appearance..." /* MainFrame_changeLineAppearanceMenu_Text */).clicked() { vm.change_line_appearance(); }
                if ui.button("R_otate" /* MainFrame_rotateMenu_Text */).clicked() { vm.rotate(); }
                if ui.button("_Stretch" /* MainFrame_stretchMenu_Text */).clicked() { vm.stretch(); }
                ui.add_enabled_ui(true /* TODO C#: CanSetLegFlagging */, |ui| {
                    ui.menu_button("_Leg Flagging" /* MainFrame_legFlaggingMenu_Text */, |ui| {
                        // NativeMenu: desenhado como barra de menus egui
                        egui::MenuBar::new().ui(ui, |ui| {
                            // ToggleType=CheckBox
                            if ui.button("No Flagging" /* MainFrame_noFlaggingMenu_Text */).clicked() { vm.set_no_flagging(); }
                            // ToggleType=CheckBox
                            if ui.button("Entire Leg Flagged" /* MainFrame_entireFlaggingMenu_Text */).clicked() { vm.set_entire_flagging(); }
                            // ToggleType=CheckBox
                            if ui.button("Beginning of Leg Flagged" /* MainFrame_beginFlaggingMenu_Text */).clicked() { vm.set_begin_flagging(); }
                            // ToggleType=CheckBox
                            if ui.button("End of Leg Flagged" /* MainFrame_endFlaggingMenu_Text */).clicked() { vm.set_end_flagging(); }
                        });
                    });
                });
                ui.separator();
                if ui.button("Change Displa_yed Courses..." /* MainFrame_changeDisplayedCoursesMenu_Text */).clicked() { vm.change_displayed_courses(); }
            });
        });
        ui.menu_button("_Reports" /* MainFrame_reportMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                if ui.button("Course _Summary" /* MainFrame_courseSummaryMenu_Text */).clicked() { vm.show_course_summary(/* CommandParameter={resx:Localize MainFrame_courseSummaryMenu_Text} */); }
                if ui.button("Event _Audit" /* MainFrame_eventAuditMenu_Text */).clicked() { vm.show_event_audit(/* CommandParameter={resx:Localize MainFrame_eventAuditMenu_Text} */); }
                if ui.button("_Leg Lengths" /* MainFrame_legLengthsMenu_Text */).clicked() { vm.show_leg_lengths(/* CommandParameter={resx:Localize MainFrame_legLengthsMenu_Text} */); }
                if ui.button("Control _Cross-reference" /* MainFrame_controlCrossrefMenu_Text */).clicked() { vm.show_control_crossref(/* CommandParameter={resx:Localize MainFrame_controlCrossrefMenu_Text} */); }
                if ui.button("Control and Leg Loa_d" /* MainFrame_controlAndLegLoadMenu_Text */).clicked() { vm.show_control_and_leg_load(/* CommandParameter={resx:Localize MainFrame_controlAndLegLoadMenu_Text} */); }
            });
        });
        ui.menu_button("_Help" /* MainFrame_helpMenu_Text */, |ui| {
            // NativeMenu: desenhado como barra de menus egui
            egui::MenuBar::new().ui(ui, |ui| {
                // atalho: F1
                if ui.button("Purple Pen _Help" /* MainFrame_helpContentsMenu_Text */).clicked() { vm.help_contents(); }
                if true /* TODO C#: IsVisibleTranslatedWebSite */ {
                    if ui.button("Purple Pen Help (Translated)" /* MainFrame_helpTranslatedMenu_Text */).clicked() { vm.help_translated(); }
                }
                ui.separator();
                if ui.button("Purple Pen _Web Site" /* MainFrame_mainWebSiteToolMenu_Text */).clicked() { vm.open_main_web_site(); }
                if ui.button("_Support/Bug Reporting" /* MainFrame_supportWebSiteMenu_Text */).clicked() { vm.open_support_web_site(); }
                if ui.button("Make a _Donation" /* MainFrame_donateWebSiteMenu_Text */).clicked() { vm.open_donate_web_site(); }
                ui.separator();
                // ToggleType=CheckBox
                if ui.button("Send Anonymous _Usage Statistics" /* MainFrame_sendStatisticsMenu_Text */).clicked() { vm.toggle_send_statistics(); }
                if vm.is_not_mac_os() {
                    ui.separator();
                }
                if vm.is_not_mac_os() {
                    if ui.button("_About Purple Pen" /* MainFrame_aboutMenu_Text */).clicked() { vm.show_about_dialog(); }
                }
                if true /* TODO C#: ShowHiddenHelpMenus */ {
                    ui.menu_button("Debug" /* MainFrame_debugMenu_Text */, |ui| {
                        // NativeMenu: desenhado como barra de menus egui
                        egui::MenuBar::new().ui(ui, |ui| {
                            if ui.button("Missing Description Translations" /* MainFrame_missingTranslationsMenuItem_Text */).clicked() { vm.show_missing_translations(); }
                            if ui.button("Crash" /* MainFrame_crashToolStripMenuItem_Text */).clicked() { vm.trigger_crash(); }
                        });
                    });
                }
                if true /* TODO C#: ShowHiddenHelpMenus */ {
                    ui.menu_button("_Translate Description Text" /* MainFrame_translateMenu_Text */, |ui| {
                        // NativeMenu: desenhado como barra de menus egui
                        egui::MenuBar::new().ui(ui, |ui| {
                            if ui.button("Add Description Language..." /* MainFrame_addDescriptionLanguageMenu_Text */).clicked() { vm.add_description_language(); }
                            if ui.button("Add Translated Texts..." /* MainFrame_addTranslatedTextsMenu_Text */).clicked() { vm.add_translated_texts(); }
                            if ui.button("Merge Symbols.xml..." /* MainFrame_mergeSymbolsMenu_Text */).clicked() { vm.merge_symbols(); }
                        });
                    });
                }
            });
        });
    });
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // TODO controlo <NativeMenuBar> (L616): ver esqueleto proprio ou controlo egui equivalente
    // Dock=Top
    // StackPanel: espacamento 2
    ui.horizontal(|ui| {
        if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.file_open_purple_pen_file(); }
        if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.save(); }
        ui.separator();
        if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.undo(); }
        if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.redo(); }
        ui.separator();
        if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.delete_selection(); }
        ui.separator();
        if crate::controlos::botao(ui, "Add Start" /* MainFrame_addStartToolStripButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.add_start(); }
        if crate::controlos::botao(ui, "Add Control" /* MainFrame_addControlToolStripButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.add_control(); }
        if crate::controlos::botao(ui, "Add Finish" /* MainFrame_addFinishToolStripButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.add_finish(); }
        ui.separator();
        if crate::controlos::botao(ui, "Add Descriptions" /* MainFrame_descriptionsToolStripMenuItem_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.add_descriptions(); }
        ui.add_enabled_ui(true /* TODO C#: CanAddMapExchangeAny */, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("" /* TODO cabecalho */, |ui| {
                    if ui.button("Map Flip at Control Point" /* MainFrame_mapFlipMenuItem_Text */).clicked() { vm.add_map_flip_control(); }
                    if ui.button("Map Exchange at Control Point" /* MainFrame_mapExchangeControlToolStripMenuItem_Text */).clicked() { vm.add_map_exchange_control(); }
                    if ui.button("Flagged Route to Map Exchange" /* MainFrame_mapExchangeSeparateToolStripMenuItem_Text */).clicked() { vm.add_map_exchange_separate(); }
                });
            });
        });
        if crate::controlos::botao(ui, "Add Variation" /* MainFrame_addVariationToolStripButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.add_variation(); }
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("" /* TODO cabecalho */, |ui| {
                if ui.button("Timed Start" /* MainFrame_mapIssuePointToolStripMenuItem_Text */).clicked() { vm.add_map_issue(); }
                if ui.button("Mandatory Crossing Point" /* MainFrame_mandatoryCrossingPointToolStripMenuItem_Text */).clicked() { vm.add_mandatory_crossing(); }
                if ui.button("Optional Crossing Point" /* MainFrame_optionalCrossingPointToolStripMenuItem_Text */).clicked() { vm.add_opt_crossing(); }
                if !true /* TODO C#: !AddOutOfBoundsUsesDangerousIcon */ {
                    if ui.button("Out Of Bounds Area" /* MainFrame_outOfBoundsToolStripMenuItem_Text */).clicked() { vm.add_out_of_bounds(); }
                }
                if true /* TODO C#: AddOutOfBoundsUsesDangerousIcon */ {
                    if ui.button("Out Of Bounds Area" /* MainFrame_outOfBoundsToolStripMenuItem_Text */).clicked() { vm.add_out_of_bounds(); }
                }
                if true /* TODO C#: IsVisibleDangerousArea */ {
                    if ui.button("Dangerous Area" /* MainFrame_dangerousToolStripMenuItem_Text */).clicked() { vm.add_dangerous(); }
                }
                if ui.button("Temporary Construction" /* MainFrame_constructionToolStripMenuItem_Text */).clicked() { vm.add_construction(); }
                if ui.button("Water Location" /* MainFrame_waterLocationToolStripMenuItem_Text */).clicked() { vm.add_water(); }
                if ui.button("First Aid Location" /* MainFrame_firstAidLocationToolStripMenuItem_Text */).clicked() { vm.add_first_aid(); }
                if ui.button("Forbidden Route Marking" /* MainFrame_forbiddenRouteMarkingToolStripMenuItem_Text */).clicked() { vm.add_forbidden(); }
                if ui.button("Uncrossable Boundary" /* MainFrame_boundaryToolStripMenuItem_Text */).clicked() { vm.add_boundary(); }
                if ui.button("Registration Mark" /* MainFrame_registrationMarkToolStripMenuItem_Text */).clicked() { vm.add_reg_mark(); }
                ui.separator();
                if ui.button("White Out Area" /* MainFrame_whiteOutToolStripMenuItem_Text */).clicked() { vm.add_white_out(); }
                if ui.button("Text" /* MainFrame_textToolStripMenuItem_Text */).clicked() { vm.add_text(); }
                if ui.button("Image" /* MainFrame_imageToolStripMenuItem_Text */).clicked() { vm.add_image(); }
                if ui.button("Line" /* MainFrame_lineToolStripMenuItem_Text */).clicked() { vm.add_line(); }
                if ui.button("Rectangle" /* MainFrame_rectangleToolStripMenuItem_Text */).clicked() { vm.add_rectangle(); }
                if ui.button("Ellipse" /* MainFrame_ellipseToolStripMenuItem_Text */).clicked() { vm.add_ellipse(); }
            });
        });
        ui.separator();
        if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.add_bend(); }
        if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.add_gap(); }
    });
    // Dock=Top
    egui::Frame::group(ui.style()).show(ui, |ui| {
    });
    // Dock=Top
    // TODO controlo <TabStrip> (L955): ver esqueleto proprio ou controlo egui equivalente
    // Grid colunas=[] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        // Grid colunas=[] linhas=[]
        egui::Grid::new("grelha_2").show(ui, |ui| {
            // Grid colunas=[] linhas=[*,Auto]
            egui::Grid::new("grelha_3").show(ui, |ui| {
                // <Panel>
                if vm.show_descriptions() {
                    // <Panel>
                    // TODO controlo <views:DescriptionViewer> (L1041): ver esqueleto proprio ou controlo egui equivalente
                }
                if vm.show_topology {
                    // <Panel>
                    // TODO controlo <resx:MapViewer> (L1055): ver esqueleto proprio ou controlo egui equivalente
                }
                if vm.show_distance_climb {
                    // <Panel>
                    // TODO controlo <views:DistanceClimbPanel> (L1075): ver esqueleto proprio ou controlo egui equivalente
                }
                ui.end_row();
                // Grid colunas=[*,*,*] linhas=[]
                egui::Grid::new("grelha_4").show(ui, |ui| {
                    if crate::controlos::botao_opcao(ui, vm.show_descriptions(), "Descriptions" /* MainFrame_radioButtonDescriptions_Text */).clicked() { vm.set_show_descriptions(true); }
                    ui.add_enabled_ui(vm.enable_topology, |ui| {
                        if crate::controlos::botao_opcao(ui, vm.show_topology, "Ordering" /* MainFrame_radioButtonTopology_Text */).clicked() { vm.show_topology = true; }
                    });
                    if crate::controlos::botao_opcao(ui, vm.show_distance_climb, "Distance/Climb" /* MainFrame_radioButtonDistanceClimb_Text */).clicked() { vm.show_distance_climb = true; }
                    ui.end_row();
                });
                ui.end_row();
            });
            ui.end_row();
            // <GridSplitter> grafico/ornamento (ver .axaml L1118)
            ui.end_row();
            // TODO controlo <views:SelectionPanel> (L1126): ver esqueleto proprio ou controlo egui equivalente
            ui.end_row();
        });
        // <GridSplitter> grafico/ornamento (ver .axaml L1131)
        // Grid colunas=[] linhas=[Auto,*]
        egui::Grid::new("grelha_5").show(ui, |ui| {
            // TODO controlo <resx:CoursePartBanner> (L1137): ver esqueleto proprio ou controlo egui equivalente
            ui.end_row();
            // TODO controlo <resx:MapViewer> (L1149): ver esqueleto proprio ou controlo egui equivalente
            ui.end_row();
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[*,Auto,Auto,Auto,Auto] linhas=[]
    egui::Grid::new("grelha_6").show(ui, |ui| {
        ui.label((vm.status_bar_text).to_string());
        ui.separator();
        ui.label((vm.map_zoom_factor).to_string() /* StringFormat 'Zoom: {0:P0 */);
        // TODO Slider Value={Binding ZoomSliderValue, Mode=TwoWay} Minimum=0 Maximum=100 (controlos::deslizador usa f32)
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label((vm.status_bar_location_display()).to_string());
        });
        ui.end_row();
    });
    // Dock=Bottom
    egui::Frame::group(ui.style()).show(ui, |ui| {
    });
    resultado
}
