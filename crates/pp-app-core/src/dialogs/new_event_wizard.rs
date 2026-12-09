//! `NewEventWizardViewModel`: the wizard that creates a new event. The state is read by the interface at each
//! frame; the commands `Next`, `Back` and `Cancel` are methods. `RequestClose` of C# is the field
//! [`NewEventWizardViewModel::close_requested`], read by the interface after each command.

use super::FileOpenSingleViewModel;
use super::support::{float_to_string, try_parse_float};
use crate::ui_text;
use pp_core::controller::CreateEventInfo;
use pp_core::core_map_util::{MapFileValidator, get_default_page_size};
use pp_core::event_db::{MapType, PrintArea, PurpleColorBlend};
use pp_core::geometry::RectangleF;
use pp_core::map_util::{get_exact_page_size, print_scale_list};
use pp_core::services::DialogService;
use pp_core::user_settings::UserSettings;
use pp_core::util::filter_invalid_path_chars;
use std::path::Path;

const MIN_SCALE: f32 = 100.0;
const MAX_SCALE: f32 = 1_000_000.0;
const MIN_DPI: f32 = 10.0;
const MAX_DPI: f32 = 10_000.0;

/// The pages of the wizard (`WizardPage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WizardPage {
    /// The title of the event.
    #[default]
    Title,
    /// The map file.
    MapFile,
    /// The scale and resolution of a bitmap or PDF map.
    BitmapScale,
    /// The print scale.
    PrintScale,
    /// The paper size.
    PaperSize,
    /// The folder of the event file.
    Directory,
    /// The IOF standards.
    Standards,
    /// The numbering of the controls.
    Numbering,
    /// The summary.
    Final,
}

const PAGE_ORDER: [WizardPage; 9] = [
    WizardPage::Title,
    WizardPage::MapFile,
    WizardPage::BitmapScale,
    WizardPage::PrintScale,
    WizardPage::PaperSize,
    WizardPage::Directory,
    WizardPage::Standards,
    WizardPage::Numbering,
    WizardPage::Final,
];

/// The new event wizard (`NewEventWizardViewModel`); its result is the information to create the event.
#[derive(Debug, Clone)]
pub struct NewEventWizardViewModel {
    /// `CurrentPage`. Setting it directly does not run `OnEnterPage` (as in C#).
    pub current_page: WizardPage,
    /// `TitleText`.
    pub title_text: String,
    /// `MapFileName`.
    pub map_file_name: String,
    /// `MapType`.
    pub map_type: MapType,
    /// `MapErrorMessage`.
    pub map_error_message: String,
    /// `ScaleText`.
    pub scale_text: String,
    /// `DpiText`.
    pub dpi_text: String,
    /// `PrintScaleText`.
    pub print_scale_text: String,
    /// `PrintScales`.
    pub print_scales: Vec<f32>,
    /// `PaperWidth`, in hundredths of an inch.
    pub paper_width: i32,
    /// `PaperHeight`.
    pub paper_height: i32,
    /// `PaperMargin`.
    pub paper_margin: i32,
    /// `PaperLandscape`.
    pub paper_landscape: bool,
    /// `UseMapDirectory`.
    pub use_map_directory: bool,
    /// `UseOtherFolder`.
    pub use_other_folder: bool,
    /// `DirectoryName`.
    pub directory_name: String,
    /// `IsMap2000`.
    pub is_map_2000: bool,
    /// `IsMap2017`.
    pub is_map_2017: bool,
    /// `IsMapSpr2019`.
    pub is_map_spr_2019: bool,
    /// `IsDescriptions2004`.
    pub is_descriptions_2004: bool,
    /// `IsDescriptions2018`.
    pub is_descriptions_2018: bool,
    /// `FirstCode`.
    pub first_code: i32,
    /// `DisallowInvertibleCodes`.
    pub disallow_invertible_codes: bool,
    /// `FinalEventPath`.
    pub final_event_path: String,
    /// `HasFinalError`.
    pub has_final_error: bool,
    /// `FinalErrorMessage`.
    pub final_error_message: String,
    /// `RequestClose`: set to `Some(result)` when the wizard asks the interface to close.
    pub close_requested: Option<bool>,
    /// The new event (`CreateEventInfo`), set by the last page.
    pub create_event_info: Option<CreateEventInfo>,
    /// The culture of the program, for the default paper (the current culture of C#).
    pub culture: String,
    map_bounds: RectangleF,
    lower_purple_map_layer: Option<i32>,
    paper_size_initialized: bool,
}

impl Default for NewEventWizardViewModel {
    /// The constructor of C#: the standards come from the user settings (2017 and 2018 by default).
    fn default() -> Self {
        let settings = UserSettings::current();
        let map_standard = settings.new_event_map_standard.unwrap_or_else(|| "2017".to_string());
        let description_standard = settings.new_event_description_standard.unwrap_or_else(|| "2018".to_string());
        let is_map_2017 = map_standard == "2017";
        let is_map_spr_2019 = map_standard == "Spr2019";
        let is_descriptions_2018 = description_standard == "2018";
        NewEventWizardViewModel {
            current_page: WizardPage::Title,
            title_text: String::new(),
            map_file_name: String::new(),
            map_type: MapType::default(),
            map_error_message: String::new(),
            scale_text: String::new(),
            dpi_text: String::new(),
            print_scale_text: String::new(),
            print_scales: Vec::new(),
            paper_width: 0,
            paper_height: 0,
            paper_margin: 0,
            paper_landscape: false,
            use_map_directory: true,
            use_other_folder: false,
            directory_name: String::new(),
            is_map_2000: !is_map_2017 && !is_map_spr_2019,
            is_map_2017,
            is_map_spr_2019,
            is_descriptions_2004: !is_descriptions_2018,
            is_descriptions_2018,
            first_code: 31,
            disallow_invertible_codes: false,
            final_event_path: String::new(),
            has_final_error: false,
            final_error_message: String::new(),
            close_requested: None,
            create_event_info: None,
            culture: "en-US".to_string(),
            map_bounds: RectangleF::default(),
            lower_purple_map_layer: None,
            paper_size_initialized: false,
        }
    }
}

impl NewEventWizardViewModel {
    /// `IsTitlePage`.
    pub fn is_title_page(&self) -> bool {
        self.current_page == WizardPage::Title
    }

    /// `IsMapFilePage`.
    pub fn is_map_file_page(&self) -> bool {
        self.current_page == WizardPage::MapFile
    }

    /// `IsBitmapScalePage`.
    pub fn is_bitmap_scale_page(&self) -> bool {
        self.current_page == WizardPage::BitmapScale
    }

    /// `IsPrintScalePage`.
    pub fn is_print_scale_page(&self) -> bool {
        self.current_page == WizardPage::PrintScale
    }

    /// `IsPaperSizePage`.
    pub fn is_paper_size_page(&self) -> bool {
        self.current_page == WizardPage::PaperSize
    }

    /// `IsDirectoryPage`.
    pub fn is_directory_page(&self) -> bool {
        self.current_page == WizardPage::Directory
    }

    /// `IsStandardsPage`.
    pub fn is_standards_page(&self) -> bool {
        self.current_page == WizardPage::Standards
    }

    /// `IsNumberingPage`.
    pub fn is_numbering_page(&self) -> bool {
        self.current_page == WizardPage::Numbering
    }

    /// `IsFinalPage`.
    pub fn is_final_page(&self) -> bool {
        self.current_page == WizardPage::Final
    }

    /// `IsLastPage`.
    pub fn is_last_page(&self) -> bool {
        self.current_page == WizardPage::Final
    }

    /// `CanGoBack`.
    pub fn can_go_back(&self) -> bool {
        self.current_page != PAGE_ORDER[0]
    }

    fn is_bitmap_or_pdf(&self) -> bool {
        self.map_type == MapType::Bitmap || self.map_type == MapType::PDF
    }

    /// `HasMapFile`.
    pub fn has_map_file(&self) -> bool {
        !self.map_file_name.is_empty()
    }

    /// `HasMapError`.
    pub fn has_map_error(&self) -> bool {
        self.has_map_file() && !self.map_error_message.is_empty()
    }

    /// `ShowMapInfo`.
    pub fn show_map_info(&self) -> bool {
        self.has_map_file() && !self.has_map_error()
    }

    /// `ShowDpiRow`.
    pub fn show_dpi_row(&self) -> bool {
        self.map_type == MapType::Bitmap
    }

    /// `ShowDirectoryName`.
    pub fn show_directory_name(&self) -> bool {
        self.use_other_folder && !self.directory_name.is_empty()
    }

    /// `MapScale`: 0 if the text is not a number.
    pub fn map_scale(&self) -> f32 {
        try_parse_float(&self.scale_text).unwrap_or(0.0)
    }

    /// `Dpi`: 0 if the text is not a number.
    pub fn dpi(&self) -> f32 {
        try_parse_float(&self.dpi_text).unwrap_or(0.0)
    }

    /// `MapScaleDisplay`.
    pub fn map_scale_display(&self) -> String {
        float_to_string(self.map_scale())
    }

    /// `DefaultPrintScale`: 0 if the text is not a number.
    pub fn default_print_scale(&self) -> f32 {
        try_parse_float(&self.print_scale_text).unwrap_or(0.0)
    }

    fn event_file_name(&self) -> String {
        format!("{}.ppen", filter_invalid_path_chars(&self.title_text))
    }

    /// `CanProceed`: the page can be left with Next.
    pub fn can_proceed(&self) -> bool {
        match self.current_page {
            WizardPage::Title => !self.title_text.is_empty(),
            WizardPage::MapFile => self.has_map_file() && !self.has_map_error(),
            WizardPage::BitmapScale => {
                (self.map_type == MapType::PDF || is_dpi_valid(&self.dpi_text)) && is_scale_valid(&self.scale_text)
            }
            WizardPage::PrintScale => self.default_print_scale() > 0.0,
            WizardPage::PaperSize => true,
            WizardPage::Directory => !self.use_other_folder || !self.directory_name.is_empty(),
            WizardPage::Standards => {
                (self.is_descriptions_2004 || self.is_descriptions_2018)
                    && (self.is_map_2000 || self.is_map_2017 || self.is_map_spr_2019)
            }
            WizardPage::Numbering => true,
            WizardPage::Final => !self.has_final_error,
        }
    }

    fn page_index(&self) -> usize {
        PAGE_ORDER.iter().position(|p| *p == self.current_page).unwrap_or(0)
    }

    /// `NextCommand`: the next page (skipping the bitmap scale page of an OCAD map), or Finish on the last one.
    pub fn next(&mut self) {
        let index = self.page_index();
        if index >= PAGE_ORDER.len() - 1 {
            self.finish();
            return;
        }
        let mut next_index = index + 1;
        if PAGE_ORDER[next_index] == WizardPage::BitmapScale && !self.is_bitmap_or_pdf() {
            next_index += 1;
        }
        self.go_to_page(PAGE_ORDER[next_index]);
    }

    /// `BackCommand`.
    pub fn back(&mut self) {
        let index = self.page_index();
        if index == 0 {
            return;
        }
        let mut previous_index = index - 1;
        if PAGE_ORDER[previous_index] == WizardPage::BitmapScale && !self.is_bitmap_or_pdf() {
            previous_index -= 1;
        }
        self.go_to_page(PAGE_ORDER[previous_index]);
    }

    /// `CancelCommand`: asks the interface to close with false.
    pub fn cancel(&mut self) {
        self.close_requested = Some(false);
    }

    fn go_to_page(&mut self, page: WizardPage) {
        self.current_page = page;
        self.on_enter_page(page);
    }

    fn on_enter_page(&mut self, page: WizardPage) {
        match page {
            WizardPage::PrintScale => {
                if self.default_print_scale() == 0.0 && self.map_scale() > 0.0 {
                    self.print_scale_text = float_to_string(self.map_scale());
                }
                self.print_scales = print_scale_list(self.map_scale());
            }
            WizardPage::PaperSize => self.initialize_paper_size(),
            WizardPage::Final => {
                self.final_event_path = self.event_full_path();
                self.has_final_error = false;
                self.final_error_message.clear();
            }
            _ => {}
        }
    }

    fn initialize_paper_size(&mut self) {
        if self.paper_size_initialized {
            return;
        }
        self.paper_size_initialized = true;
        let print_scale_ratio =
            if self.map_scale() > 0.0 { self.default_print_scale() / self.map_scale() } else { 1.0 };
        if !self.map_bounds.is_empty() && (self.map_type == MapType::PDF || self.map_type == MapType::Bitmap) {
            let page = get_exact_page_size(self.map_bounds, print_scale_ratio);
            self.paper_width = page.page_width;
            self.paper_height = page.page_height;
            self.paper_margin = 0;
            self.paper_landscape = page.landscape;
        } else if let Ok(page) = get_default_page_size(self.map_bounds, print_scale_ratio, &self.culture) {
            self.paper_width = page.page_width;
            self.paper_height = page.page_height;
            self.paper_margin = page.page_margin;
            self.paper_landscape = page.landscape;
        }
    }

    /// `ChooseMapFileCommand`: asks for a map file and validates it. The dialog service runs the file dialog;
    /// the controller is not involved.
    pub fn choose_map_file(&mut self, dialogs: &dyn DialogService, validator: &MapFileValidator) {
        let mut file_vm = FileOpenSingleViewModel {
            file_filters: ui_text::CHANGE_MAP_FILE_FILE_FILTER().to_string(),
            ..FileOpenSingleViewModel::default()
        };
        if dialogs.show_dialog(&mut file_vm)
            && let Some(file) = file_vm.selected_file
        {
            self.map_file_name = file;
            self.validate_map_file(validator);
        }
    }

    /// `ValidateMapFile`: reads the type, scale, resolution, bounds and lower purple layer of the map file.
    pub fn validate_map_file(&mut self, validator: &MapFileValidator) {
        if self.map_file_name.is_empty() {
            self.map_type = MapType::None;
            self.map_error_message.clear();
            return;
        }
        match validator.validate(&self.map_file_name) {
            Ok(validation) => {
                let info = validation.info;
                self.map_type = info.map_type;
                self.map_error_message.clear();
                self.map_bounds = info.map_bounds;
                self.lower_purple_map_layer = validation.lower_purple_layer;
                self.paper_size_initialized = false; // recompute the paper size for the new map
                if info.map_type == MapType::OCAD {
                    self.scale_text = float_to_string(info.scale);
                } else if info.map_type == MapType::Bitmap {
                    self.dpi_text = float_to_string(info.dpi);
                    self.scale_text = "15000".to_string();
                } else if info.map_type == MapType::PDF {
                    self.scale_text = "15000".to_string();
                }
            }
            Err(message) => {
                self.map_type = MapType::None;
                self.map_error_message = message;
                self.map_bounds = RectangleF::default();
                self.lower_purple_map_layer = None;
            }
        }
    }

    fn event_directory(&self) -> String {
        if self.use_map_directory {
            Path::new(&self.map_file_name).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
        } else {
            self.directory_name.clone()
        }
    }

    fn event_full_path(&self) -> String {
        Path::new(&self.event_directory()).join(self.event_file_name()).to_string_lossy().into_owned()
    }

    fn finish(&mut self) {
        let info = self.create_info();
        let result = Self::try_create_event(&info);
        self.create_event_info = Some(info);
        match result {
            Ok(()) => self.close_requested = Some(true),
            Err(message) => {
                self.final_error_message = message;
                self.has_final_error = true;
            }
        }
    }

    fn create_info(&self) -> CreateEventInfo {
        let map_standard = if self.is_map_2017 {
            "2017"
        } else if self.is_map_spr_2019 {
            "Spr2019"
        } else {
            "2000"
        };
        let (blend, lower_purple_layer) = if self.map_type == MapType::OCAD && self.lower_purple_map_layer.is_some() {
            (PurpleColorBlend::UpperLowerPurple, self.lower_purple_map_layer)
        } else {
            (PurpleColorBlend::Blend, None)
        };
        CreateEventInfo {
            title: self.title_text.clone(),
            event_file_name: self.event_full_path(),
            map_type: self.map_type,
            map_file_name: self.map_file_name.clone(),
            scale: self.map_scale(),
            all_controls_print_scale: self.default_print_scale(),
            dpi: self.dpi(),
            first_code: self.first_code,
            disallow_invertible_codes: self.disallow_invertible_codes,
            description_lang_id: None, // use the default description language
            print_area: PrintArea {
                auto_print_area: true,
                restrict_to_page_size: true,
                page_width: self.paper_width,
                page_height: self.paper_height,
                page_margins: self.paper_margin,
                page_landscape: self.paper_landscape,
                ..PrintArea::default()
            },
            description_standard: if self.is_descriptions_2018 { "2018" } else { "2004" }.to_string(),
            map_standard: map_standard.to_string(),
            blend,
            lower_purple_layer,
        }
    }

    /// `TryCreateEvent`: creates the folder and an empty event file; the error is the message to show.
    fn try_create_event(info: &CreateEventInfo) -> Result<(), String> {
        let path = Path::new(&info.event_file_name);
        let directory = path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        if !directory.is_empty() && !Path::new(&directory).exists() {
            std::fs::create_dir_all(&directory)
                .map_err(|e| format!("{}\r\n{}", ui_text::CANNOT_CREATE_DIRECTORY().replace("{0}", &directory), e))?;
        }
        let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if path.exists() {
            return Err(ui_text::FILE_ALREADY_EXISTS().replace("{0}", &file_name));
        }
        std::fs::write(path, [0u8])
            .map_err(|e| format!("{}\r\n{}", pp_core::misc_text::CANNOT_CREATE_FILE().replace("{0}", &file_name), e))
    }
}

fn is_scale_valid(text: &str) -> bool {
    try_parse_float(text).is_some_and(|scale| (MIN_SCALE..=MAX_SCALE).contains(&scale))
}

fn is_dpi_valid(text: &str) -> bool {
    try_parse_float(text).is_some_and(|dpi| (MIN_DPI..=MAX_DPI).contains(&dpi))
}
