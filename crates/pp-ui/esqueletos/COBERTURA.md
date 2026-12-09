# Cobertura dos esqueletos egui (lote 5.5-0)

Gerado por `rust/tools/esqueleto-egui/gerar.sh`. Uma ligacao e cada `{Binding ...}` ou `<Binding>` dos `.axaml`; conta como resolvida quando o primeiro segmento do caminho (em snake_case) existe como campo ou metodo publico do ViewModel Rust. Ligacoes a elementos (`#nome`), `$parent`, `$self` e `.` nao sao contadas (n/a). Comandos: `Command="{Binding XCommand}"` resolvido quando existe o metodo `x`.

## Totais

| Medida | Valor |
|---|---|
| Janelas e controlos com esqueleto | 77 |
| Elementos visuais | 1703 |
| Ligacoes resolvidas | 692 de 884 (78.3 %) |
| Ligacoes n/a (elementos, `$parent`, `.`) | 20 |
| Comandos resolvidos | 188 de 202 |
| Handlers de code-behind | 144 |
| Chaves de traducao nao encontradas | 0 |

## Por janela

| Ficheiro | Raiz | Elementos | Ligacoes res./total | % | Comandos res./total | Handlers | ViewModel |
|---|---|---|---|---|---|---|---|
| App | Application (sem esqueleto) | - | - | - | - | - | - |
| CoursePartBanner | UserControl | 7 | 11/11 | 100 % | 1/1 | 0 | CoursePartBannerViewModel |
| CourseSelector | UserControl | 9 | 0/4 | 0 % | 0/0 | 3 | - |
| DescriptionPopup | UserControl | 1 | 0/0 | - | 0/0 | 0 | DescriptionPopupViewModel |
| DescriptionViewer | UserControl | 2 | 2/4 | 50 % | 0/0 | 0 | DescriptionViewerViewModel |
| AboutDialog | Window | 13 | 0/2 | 0 % | 0/0 | 3 | AboutDialogViewModel |
| AddCourseDialog | Window | 54 | 27/27 | 100 % | 0/0 | 2 | AddCourseDialogViewModel |
| AddTextLineDialog | Window | 17 | 7/7 | 100 % | 0/0 | 2 | AddTextLineDialogViewModel |
| AddVariationDialog | Window | 20 | 11/11 | 100 % | 0/0 | 2 | AddVariationDialogViewModel |
| AllControlsPropertiesDialog | Window | 19 | 3/3 | 100 % | 0/0 | 2 | AllControlsPropertiesDialogViewModel |
| AutoNumberingDialog | Window | 16 | 4/4 | 100 % | 0/0 | 2 | AutoNumberingDialogViewModel |
| ChangeAllCodesDialog | Window | 11 | 3/4 | 75 % | 0/0 | 2 | ChangeAllCodesDialogViewModel |
| ChangeCourseOrderDialog | Window | 19 | 5/5 | 100 % | 2/2 | 2 | ChangeCourseOrderDialogViewModel |
| ChangeSpecialCoursesDialog | Window | 8 | 0/0 | - | 0/0 | 2 | ChangeSpecialCoursesDialogViewModel |
| ColorChooserDialog | Window | 16 | 0/4 | 0 % | 0/0 | 2 | ColorChooserDialogViewModel (sem Rust) |
| CourseAppearanceDialog | Window | 72 | 31/31 | 100 % | 0/0 | 2 | CourseAppearanceDialogViewModel |
| CourseLoadDialog | Window | 11 | 2/3 | 67 % | 0/0 | 2 | CourseLoadDialogViewModel |
| CoursePartPropertiesDialog | Window | 8 | 1/2 | 50 % | 0/0 | 2 | CoursePartPropertiesDialogViewModel |
| CrashDialog | Window | 17 | 0/14 | 0 % | 0/0 | 3 | CrashDialogViewModel (sem Rust) |
| CreateGpxDialog | Window | 14 | 1/2 | 50 % | 0/0 | 2 | CreateGpxDialogViewModel |
| CreateImageFilesDialog | Window | 37 | 11/16 | 69 % | 0/0 | 3 | CreateImageFilesDialogViewModel |
| CreateKmlFilesDialog | Window | 23 | 3/8 | 38 % | 0/0 | 3 | CreateKmlFilesDialogViewModel |
| CreateOcadFilesDialog | Window | 23 | 4/11 | 36 % | 0/0 | 3 | CreateOcadFilesDialogViewModel |
| CreatePdfCoursesDialog | Window | 44 | 11/16 | 69 % | 0/0 | 4 | CreatePdfCoursesDialogViewModel |
| CreateRouteGadgetDialog | Window | 26 | 3/7 | 43 % | 0/0 | 4 | CreateRouteGadgetDialogViewModel |
| CustomSymbolTextDialog | Window | 29 | 19/21 | 90 % | 1/2 | 2 | CustomSymbolTextDialogViewModel |
| EnterSymbolTextDialog | Window | 27 | 21/23 | 91 % | 0/0 | 2 | EnterSymbolTextDialogViewModel |
| ErrorDetailsDialog | Window | 5 | 0/1 | 0 % | 0/0 | 2 | ErrorDetailsDialogViewModel (sem Rust) |
| EventFileDialog | Window | 22 | 10/10 | 100 % | 1/1 | 2 | EventFileDialogViewModel |
| LegAssignmentsDialog | Window | 12 | 2/3 | 67 % | 0/0 | 3 | LegAssignmentsDialogViewModel |
| LicenseDialog | Window | 6 | 0/1 | 0 % | 0/0 | 2 | LicenseDialogViewModel (sem Rust) |
| LinePropertiesDialog | Window | 31 | 22/22 | 100 % | 0/0 | 2 | LinePropertiesDialogViewModel |
| MapIssueChoiceDialog | Window | 23 | 0/0 | - | 0/0 | 4 | MapIssueChoiceDialogViewModel |
| MessageBoxDialog | Window | 10 | 1/1 | 100 % | 0/0 | 4 | MessageBoxDialogViewModel |
| MissingFontsDialog | Window | 9 | 3/3 | 100 % | 0/0 | 1 | MissingFontsDialogViewModel |
| MoveAllControlsDialog | Window | 13 | 0/4 | 0 % | 0/0 | 2 | MoveAllControlsDialogViewModel |
| MoveControlChoiceDialog | Window | 22 | 3/3 | 100 % | 0/0 | 3 | MoveControlChoiceDialogViewModel |
| NonPrintableObjectsDialog | Window | 10 | 3/3 | 100 % | 0/0 | 2 | NonPrintableObjectsDialogViewModel |
| OperationInProgressDialog | Window | 4 | 2/3 | 67 % | 0/0 | 1 | OperationInProgressDialogViewModel |
| OverwritingFilesDialog | Window | 6 | 1/1 | 100 % | 0/0 | 2 | OverwritingFilesDialogViewModel |
| PageSetupDialog | Window | 5 | 7/7 | 100 % | 0/0 | 2 | PageSetupDialogViewModel |
| PdfConversionInProgressDialog | Window | 7 | 0/5 | 0 % | 0/0 | 1 | PdfConversionInProgressDialogViewModel (sem Rust) |
| PrintCoursesDialog | Window | 35 | 10/11 | 91 % | 1/1 | 3 | PrintCoursesDialogViewModel |
| PrintDescriptionsDialog | Window | 47 | 18/20 | 90 % | 1/2 | 4 | PrintDescriptionsDialogViewModel |
| PrintPreviewDialog | Window | 28 | 11/13 | 85 % | 4/4 | 2 | PrintPreviewDialogViewModel |
| PrintPunchesDialog | Window | 36 | 14/17 | 82 % | 1/3 | 4 | PrintPunchesDialogViewModel |
| PunchCardLayoutDialog | Window | 23 | 6/6 | 100 % | 0/0 | 2 | PunchCardLayoutDialogViewModel |
| PunchPatternDialog | Window | 13 | 5/6 | 83 % | 0/1 | 2 | PunchPatternDialogViewModel |
| ReportDialog | Window | 10 | 2/2 | 100 % | 0/0 | 2 | ReportDialogViewModel |
| SelectLocationsForMoveDialog | Window | 33 | 3/26 | 12 % | 1/1 | 2 | SelectLocationsForMoveDialogViewModel |
| SelectVariationsDialog | Window | 29 | 19/19 | 100 % | 0/0 | 2 | SelectVariationsDialogViewModel |
| SetPrintAreaDialog | Window | 12 | 6/6 | 100 % | 0/0 | 2 | SetPrintAreaDialogViewModel |
| SwitchLanguageDialog | Window | 11 | 4/4 | 100 % | 0/0 | 2 | SwitchLanguageDialogViewModel |
| TeamVariationsDialog | Window | 23 | 7/7 | 100 % | 3/3 | 2 | TeamVariationsDialogViewModel |
| TerrainSettingsDialog | Window | 61 | 19/20 | 95 % | 0/1 | 2 | TerrainSettingsDialogViewModel |
| TextPropertiesDialog | Window | 43 | 16/16 | 100 % | 0/0 | 14 | TextPropertiesDialogViewModel |
| UnusedControlsDialog | Window | 9 | 0/3 | 0 % | 0/0 | 2 | UnusedControlsDialogViewModel |
| UpdateAvailableDialog | Window | 14 | 10/10 | 100 % | 1/1 | 3 | UpdateAvailableDialogViewModel |
| ViewAdditionalCoursesDialog | Window | 8 | 1/1 | 100 % | 0/0 | 2 | ViewAdditionalCoursesDialogViewModel |
| DistanceClimbPanel | UserControl | 60 | 43/46 | 93 % | 3/6 | 0 | DistanceClimbViewModel |
| DotGrid | UserControl | 0 | 0/0 | - | 0/0 | 0 | - |
| InitialScreenWindow | Window | 18 | 10/10 | 100 % | 1/1 | 1 | InitialScreenViewModel |
| MainWindow | Window | 306 | 199/271 | 73 % | 162/167 | 0 | MainWindowViewModel |
| MapViewer | UserControl | 1 | 0/0 | - | 0/0 | 0 | - |
| PaperSizeControl | UserControl | 36 | 0/0 | - | 0/0 | 0 | - |
| PrintPageViewer | UserControl | 1 | 0/0 | - | 0/0 | 0 | - |
| SelectionPanel | UserControl | 2 | 0/0 | - | 0/0 | 0 | - |
| SpecialColorChooser | UserControl | 6 | 0/3 | 0 % | 0/0 | 1 | - |
| NewEventBitmapScalePage | UserControl | 11 | 5/5 | 100 % | 0/0 | 0 | NewEventWizardViewModel |
| NewEventDirectoryPage | UserControl | 7 | 5/5 | 100 % | 0/0 | 1 | NewEventWizardViewModel |
| NewEventFinalPage | UserControl | 6 | 3/3 | 100 % | 0/0 | 0 | NewEventWizardViewModel |
| NewEventMapFilePage | UserControl | 17 | 5/5 | 100 % | 1/1 | 0 | NewEventWizardViewModel |
| NewEventNumberingPage | UserControl | 7 | 2/2 | 100 % | 0/0 | 0 | NewEventWizardViewModel |
| NewEventPaperSizePage | UserControl | 4 | 4/4 | 100 % | 0/0 | 0 | NewEventWizardViewModel |
| NewEventPrintScalePage | UserControl | 10 | 3/3 | 100 % | 0/0 | 0 | NewEventWizardViewModel |
| NewEventStandardsPage | UserControl | 13 | 0/5 | 0 % | 0/0 | 0 | NewEventWizardViewModel |
| NewEventTitlePage | UserControl | 5 | 1/1 | 100 % | 0/0 | 0 | NewEventWizardViewModel |
| NewEventWizard | Window | 30 | 27/27 | 100 % | 4/4 | 0 | NewEventWizardViewModel |

## Elementos sem equivalente automatico (contagem)

- DataGridTemplateColumn: 5
- MenuFlyout: 1
- NativeMenuBar: 1
- NativeWebView: 2
- PathIcon: 3
- TabStrip: 1
- TreeView: 1
- avutil:PanAndZoom: 2
- avutil:SkiaDrawingView: 5
- avutil:SkiaScrollableDrawingView: 1
- controls:GraphicsBitmapControl: 1
- controls:RecordedPageThumbnail: 1
- html:HtmlPanel: 2
- resx:CoursePartBanner: 1
- resx:MapViewer: 2
- views:CourseSelector: 10
- views:DescriptionViewer: 1
- views:DistanceClimbPanel: 1
- views:DotGrid: 1
- views:PaperSizeControl: 3
- views:PrintPageViewer: 1
- views:SelectionPanel: 1
- views:SpecialColorChooser: 2
- wiz:NewEventBitmapScalePage: 1
- wiz:NewEventDirectoryPage: 1
- wiz:NewEventFinalPage: 1
- wiz:NewEventMapFilePage: 1
- wiz:NewEventNumberingPage: 1
- wiz:NewEventPaperSizePage: 1
- wiz:NewEventPrintScalePage: 1
- wiz:NewEventStandardsPage: 1
- wiz:NewEventTitlePage: 1

## Ligacoes nao resolvidas por janela

### CourseSelector
- L77 TreeDataTemplate ItemsSource=Children -> children (nao encontrado)
- L85 CheckBox Content=Name -> name (nao encontrado)
- L85 CheckBox IsChecked=IsChecked -> is_checked (nao encontrado)
- L89 Button IsVisible=IsVariationsButtonVisible -> is_variations_button_visible (nao encontrado)
### DescriptionViewer
- L1 UserControl SelectLineCommand=SelectLineCommand -> select_line_command (nao encontrado)
- L1 UserControl DescriptionChangeCommand=DescriptionChangeCommand -> description_change_command (nao encontrado)
### AboutDialog
- L91 Binding Path=PrettyVersion -> pretty_version (nao encontrado)
- L98 TextBlock Text=BitnessText -> bitness_text (nao encontrado)
### ChangeAllCodesDialog
- L152 DataGridTextColumn Binding=OldCode -> old_code (nao encontrado)
### ColorChooserDialog
- L69 NumericUpDown Value=Cyan -> cyan (nao encontrado)
- L83 NumericUpDown Value=Magenta -> magenta (nao encontrado)
- L96 NumericUpDown Value=Yellow -> yellow (nao encontrado)
- L108 NumericUpDown Value=Black -> black (nao encontrado)
### CourseLoadDialog
- L141 DataGridTextColumn Binding=CourseName -> course_name (nao encontrado)
### CoursePartPropertiesDialog
- L72 CheckBox IsChecked=ShowFinish -> show_finish (nao encontrado)
### CrashDialog
- L52 CheckBox IsChecked=SendErrorReport -> send_error_report (nao encontrado)
- L73 TextBlock Opacity=DescriptionOpacity -> description_opacity (nao encontrado)
- L81 TextBox Text=UserDescription -> user_description (nao encontrado)
- L81 TextBox Opacity=DescriptionOpacity -> description_opacity (nao encontrado)
- L81 TextBox IsHitTestVisible=SendErrorReport -> send_error_report (nao encontrado)
- L97 TextBlock IsVisible=CanContinue -> can_continue (nao encontrado)
- L102 TextBlock IsVisible=!CanContinue -> can_continue (nao encontrado)
- L109 TextBlock IsVisible=HasRecoverableChanges -> has_recoverable_changes (nao encontrado)
- L119 StackPanel IsVisible=IsSending -> is_sending (nao encontrado)
- L138 Button IsVisible=CanContinue -> can_continue (nao encontrado)
- L138 Button IsDefault=CanContinue -> can_continue (nao encontrado)
- L138 Button IsEnabled=!IsSending -> is_sending (nao encontrado)
- L149 Button IsDefault=!CanContinue -> can_continue (nao encontrado)
- L149 Button IsEnabled=!IsSending -> is_sending (nao encontrado)
### CreateGpxDialog
- L83 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
### CreateImageFilesDialog
- L73 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
- L165 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
- L169 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
- L173 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
- L180 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
### CreateKmlFilesDialog
- L75 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
- L116 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
- L120 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
- L124 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
- L131 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
### CreateOcadFilesDialog
- L75 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
- L118 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
- L122 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
- L126 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
- L133 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
- L133 TextBox IsVisible=IsOtherDirectoryVisible -> is_other_directory_visible (nao encontrado)
- L137 Button IsVisible=IsOtherDirectoryVisible -> is_other_directory_visible (nao encontrado)
### CreatePdfCoursesDialog
- L86 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
- L188 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
- L192 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
- L196 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
- L203 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
### CreateRouteGadgetDialog
- L116 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
- L120 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
- L124 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
- L131 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
### CustomSymbolTextDialog
- L86 GraphicsBitmapControl Source=SymbolImage -> symbol_image (nao encontrado)
- L154 Button Command=ChangeTextCommand -> change_text (nao encontrado)
### EnterSymbolTextDialog
- L202 DataGridTextColumn Binding=Gender -> gender (nao encontrado)
- L208 DataGridTextColumn Binding=NounCase -> noun_case (nao encontrado)
### ErrorDetailsDialog
- L63 TextBox Text=ExceptionText -> exception_text (nao encontrado)
### LegAssignmentsDialog
- L152 DataGridTextColumn Binding=Branch -> branch (nao encontrado)
### LicenseDialog
- L64 TextBox Text=LicenseText -> license_text (nao encontrado)
### MoveAllControlsDialog
- L72 RadioButton IsChecked=IsMove -> is_move (nao encontrado)
- L77 RadioButton IsChecked=IsMoveScale -> is_move_scale (nao encontrado)
- L81 RadioButton IsChecked=IsMoveRotate -> is_move_rotate (nao encontrado)
- L85 RadioButton IsChecked=IsMoveRotateScale -> is_move_rotate_scale (nao encontrado)
### OperationInProgressDialog
- L61 ProgressBar Value=ProgressValue -> progress_value (nao encontrado)
### PdfConversionInProgressDialog
- L64 ProgressBar Value=ProgressValue -> progress_value (nao encontrado)
- L64 ProgressBar IsIndeterminate=IsIndeterminate -> is_indeterminate (nao encontrado)
- L73 TextBlock IsVisible=HasError -> has_error (nao encontrado)
- L82 TextBox Text=ErrorMessage -> error_message (nao encontrado)
- L82 TextBox IsVisible=HasError -> has_error (nao encontrado)
### PrintCoursesDialog
- L116 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
### PrintDescriptionsDialog
- L153 Button Command=ChangeMarginsCommand -> change_margins (nao encontrado)
- L169 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
### PrintPreviewDialog
- L177 TextBlock Text=PageNumber -> page_number (nao encontrado)
- L195 PrintPageViewer ColorConverter=ColorConverter -> color_converter (nao encontrado)
### PrintPunchesDialog
- L154 Button Command=ChangeMarginsCommand -> change_margins (nao encontrado)
- L170 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
- L218 Button Command=ShowPunchCardLayoutCommand -> show_punch_card_layout (nao encontrado)
### PunchPatternDialog
- L56 Button Command=ShowFormatCommand -> show_format (nao encontrado)
### SelectLocationsForMoveDialog
- L75 Button IsVisible=ShowConfirmButton -> show_confirm_button (nao encontrado)
- L75 Button IsDefault=ConfirmIsDefault -> confirm_is_default (nao encontrado)
- L82 Button IsVisible=ShowBackButton -> show_back_button (nao encontrado)
- L82 Button IsDefault=BackIsDefault -> back_is_default (nao encontrado)
- L105 Path IsVisible=IsSelectFirstControlStage -> is_select_first_control_stage (nao encontrado)
- L107 TextBlock Classes.active=IsSelectFirstControlStage -> is_select_first_control_stage (nao encontrado)
- L114 Path IsVisible=IsMoveFirstControlStage -> is_move_first_control_stage (nao encontrado)
- L116 TextBlock Classes.active=IsMoveFirstControlStage -> is_move_first_control_stage (nao encontrado)
- L123 Path IsVisible=IsSelectSecondControlStage -> is_select_second_control_stage (nao encontrado)
- L125 TextBlock Classes.active=IsSelectSecondControlStage -> is_select_second_control_stage (nao encontrado)
- L132 Path IsVisible=IsMoveSecondControlStage -> is_move_second_control_stage (nao encontrado)
- L134 TextBlock Classes.active=IsMoveSecondControlStage -> is_move_second_control_stage (nao encontrado)
- L141 Path IsVisible=IsConfirmStage -> is_confirm_stage (nao encontrado)
- L143 TextBlock Classes.active=IsConfirmStage -> is_confirm_stage (nao encontrado)
- L153 Grid IsVisible=ShowOffsets -> show_offsets (nao encontrado)
- L161 TextBlock Text=XOffsetText -> x_offset_text (nao encontrado)
- L167 TextBlock Text=YOffsetText -> y_offset_text (nao encontrado)
- L170 TextBlock IsVisible=ShowScale -> show_scale (nao encontrado)
- L174 TextBlock IsVisible=ShowScale -> show_scale (nao encontrado)
- L174 TextBlock Text=ScaleText -> scale_text (nao encontrado)
- L178 TextBlock IsVisible=ShowRotation -> show_rotation (nao encontrado)
- L182 TextBlock IsVisible=ShowRotation -> show_rotation (nao encontrado)
- L182 TextBlock Text=RotationText -> rotation_text (nao encontrado)
### TerrainSettingsDialog
- L99 Button Command=RunAnalysisCommand -> run_analysis (nao encontrado)
### UnusedControlsDialog
- L68 ListBox ItemsSource=ControlItems -> control_items (nao encontrado)
- L76 CheckBox Content=Name -> name (nao encontrado)
- L76 CheckBox IsChecked=IsChecked -> is_checked (nao encontrado)
### DistanceClimbPanel
- L95 Button Command=TerrainSettingsCommand -> terrain_settings (nao encontrado)
- L145 Button Command=$parent[ItemsControl].((vm:DistanceClimbViewModel)DataContext).DeleteRouteCommand -> $parent[items_control].((vm:distance_climb_view_model)data_context).delete_route (nao encontrado)
- L160 Button Command=ResetClimbCommand -> reset_climb (nao encontrado)
### MainWindow
- L161 NativeMenuItem IsVisible=IsVisibleSetPrintAreaThisPart -> is_visible_set_print_area_this_part (nao encontrado)
- L185 NativeMenuItem IsVisible=CanCancelMode -> can_cancel_mode (nao encontrado)
- L189 NativeMenuItem IsVisible=CanClearSelection -> can_clear_selection (nao encontrado)
- L243 NativeMenuItem IsChecked=Zoom50Checked -> zoom50_checked (nao encontrado)
- L246 NativeMenuItem IsChecked=Zoom100Checked -> zoom100_checked (nao encontrado)
- L249 NativeMenuItem IsChecked=Zoom150Checked -> zoom150_checked (nao encontrado)
- L252 NativeMenuItem IsChecked=Zoom200Checked -> zoom200_checked (nao encontrado)
- L255 NativeMenuItem IsChecked=Zoom300Checked -> zoom300_checked (nao encontrado)
- L258 NativeMenuItem IsChecked=Zoom500Checked -> zoom500_checked (nao encontrado)
- L261 NativeMenuItem IsChecked=Zoom1000Checked -> zoom1000_checked (nao encontrado)
- L271 NativeMenuItem IsChecked=IntensityVeryLowChecked -> intensity_very_low_checked (nao encontrado)
- L274 NativeMenuItem IsChecked=IntensityLowChecked -> intensity_low_checked (nao encontrado)
- L277 NativeMenuItem IsChecked=IntensityMediumChecked -> intensity_medium_checked (nao encontrado)
- L280 NativeMenuItem IsChecked=IntensityHighChecked -> intensity_high_checked (nao encontrado)
- L283 NativeMenuItem IsChecked=IntensityFullChecked -> intensity_full_checked (nao encontrado)
- L291 NativeMenuItem IsChecked=ThemeLightChecked -> theme_light_checked (nao encontrado)
- L294 NativeMenuItem IsChecked=ThemeDarkChecked -> theme_dark_checked (nao encontrado)
- L297 NativeMenuItem IsChecked=ThemeSystemChecked -> theme_system_checked (nao encontrado)
- L305 NativeMenuItem IsChecked=QualityUltraChecked -> quality_ultra_checked (nao encontrado)
- L308 NativeMenuItem IsChecked=QualityHighChecked -> quality_high_checked (nao encontrado)
- L311 NativeMenuItem IsChecked=QualityMediumChecked -> quality_medium_checked (nao encontrado)
- L314 NativeMenuItem IsChecked=QualityLowChecked -> quality_low_checked (nao encontrado)
- L317 NativeMenuItem IsChecked=QualityMinimumChecked -> quality_minimum_checked (nao encontrado)
- L323 NativeMenuItem IsChecked=ShowPrintArea -> show_print_area (nao encontrado)
- L326 NativeMenuItem IsChecked=ShowToolTips -> show_tool_tips (nao encontrado)
- L332 NativeMenuItem IsChecked=ViewAllControlsChecked -> view_all_controls_checked (nao encontrado)
- L338 NativeMenuItem IsVisible=IsVisibleClearOtherCourses -> is_visible_clear_other_courses (nao encontrado)
- L380 NativeMenuItem IsVisible=!AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
- L384 NativeMenuItem IsVisible=AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
- L388 NativeMenuItem IsVisible=IsVisibleDangerousArea -> is_visible_dangerous_area (nao encontrado)
- L435 NativeMenuItem IsChecked=DescriptionStd2004Checked -> description_std2004_checked (nao encontrado)
- L435 NativeMenuItem Command=SetDescriptionStd2004Command -> set_description_std2004 (nao encontrado)
- L438 NativeMenuItem IsChecked=DescriptionStd2018Checked -> description_std2018_checked (nao encontrado)
- L438 NativeMenuItem Command=SetDescriptionStd2018Command -> set_description_std2018 (nao encontrado)
- L442 NativeMenuItem IsChecked=MapStd2000Checked -> map_std2000_checked (nao encontrado)
- L442 NativeMenuItem Command=SetMapStd2000Command -> set_map_std2000 (nao encontrado)
- L445 NativeMenuItem IsChecked=MapStd2017Checked -> map_std2017_checked (nao encontrado)
- L445 NativeMenuItem Command=SetMapStd2017Command -> set_map_std2017 (nao encontrado)
- L448 NativeMenuItem IsChecked=MapStdSpr2019Checked -> map_std_spr2019_checked (nao encontrado)
- L448 NativeMenuItem Command=SetMapStdSpr2019Command -> set_map_std_spr2019 (nao encontrado)
- L492 NativeMenuItem Icon=CanAddBend -> can_add_bend (nao encontrado)
- L500 NativeMenuItem Icon=CanAddGap -> can_add_gap (nao encontrado)
- L517 NativeMenuItem IsEnabled=CanSetLegFlagging -> can_set_leg_flagging (nao encontrado)
- L520 NativeMenuItem IsChecked=NoFlaggingChecked -> no_flagging_checked (nao encontrado)
- L523 NativeMenuItem IsChecked=EntireFlaggingChecked -> entire_flagging_checked (nao encontrado)
- L526 NativeMenuItem IsChecked=BeginFlaggingChecked -> begin_flagging_checked (nao encontrado)
- L529 NativeMenuItem IsChecked=EndFlaggingChecked -> end_flagging_checked (nao encontrado)
- L566 NativeMenuItem IsVisible=IsVisibleTranslatedWebSite -> is_visible_translated_web_site (nao encontrado)
- L577 NativeMenuItem IsChecked=SendStatisticsChecked -> send_statistics_checked (nao encontrado)
- L587 NativeMenuItem IsVisible=ShowHiddenHelpMenus -> show_hidden_help_menus (nao encontrado)
- L597 NativeMenuItem IsVisible=ShowHiddenHelpMenus -> show_hidden_help_menus (nao encontrado)
- L636 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
- L637 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
- L652 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
- L653 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
- L669 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
- L670 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
- L685 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
- L686 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
- L702 Binding Path=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
- L703 Binding Path=ActualThemeVariant -> actual_theme_variant (nao encontrado)
- L755 Menu IsEnabled=CanAddMapExchangeAny -> can_add_map_exchange_any (nao encontrado)
- L827 MenuItem IsVisible=!AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
- L834 MenuItem IsVisible=AddOutOfBoundsUsesDangerousIcon -> add_out_of_bounds_uses_dangerous_icon (nao encontrado)
- L841 MenuItem IsVisible=IsVisibleDangerousArea -> is_visible_dangerous_area (nao encontrado)
- L930 Image Source=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
- L942 Image Source=IsEffectivelyEnabled -> is_effectively_enabled (nao encontrado)
- L1041 DescriptionViewer DataContext=DescriptionViewerViewModel -> description_viewer_view_model (nao encontrado)
- L1075 DistanceClimbPanel DataContext=DistanceClimbViewModel -> distance_climb_view_model (nao encontrado)
- L1137 CoursePartBanner DataContext=CoursePartBannerViewModel -> course_part_banner_view_model (nao encontrado)
- L1149 MapViewer MapDisplay=MapDisplay -> map_display (nao encontrado)
- L1149 MapViewer RenderScale=MapRenderScale -> map_render_scale (nao encontrado)
### SpecialColorChooser
- L30 Border Background=SwatchBrush -> swatch_brush (nao encontrado)
- L30 Border IsVisible=HasSwatch -> has_swatch (nao encontrado)
- L35 TextBlock Text=Name -> name (nao encontrado)
### NewEventStandardsPage
- L31 RadioButton IsChecked=IsMap2000 -> is_map2000 (nao encontrado)
- L34 RadioButton IsChecked=IsMap2017 -> is_map2017 (nao encontrado)
- L37 RadioButton IsChecked=IsMapSpr2019 -> is_map_spr2019 (nao encontrado)
- L48 RadioButton IsChecked=IsDescriptions2004 -> is_descriptions2004 (nao encontrado)
- L51 RadioButton IsChecked=IsDescriptions2018 -> is_descriptions2018 (nao encontrado)
