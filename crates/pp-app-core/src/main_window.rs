//! `MainWindowViewModel.cs` (phase 5, batch 5.2c-1): the state of the main window, its update at idle time and
//! the mouse events of the two map viewers. The commands of the menus and toolbar are in
//! [`crate::main_window_commands`], the user interface of the controller in [`crate::user_interface`].
//!
//! The observable properties of C# are public fields, read by the interface (egui) at each frame; the
//! properties whose change runs code in C# (`OnShowTopologyChanged`, `OnSelectedTabIndexChanged` and the others)
//! have setters. The main window owns the controller behind a mutex ([`crate::SharedController`]): the dialogs
//! that need the controller while they are open get a clone of it, and the main window does not hold the lock
//! while it shows a dialog of its own (the dialogs opened by the controller run with the lock held; see [`crate`]). The map display belongs to the controller; the interface draws it through
//! [`MainWindowViewModel::controller`].

use crate::course_part_banner::CoursePartBannerViewModel;
use crate::description_popup::SymbolImageCache;
use crate::description_viewer::{DescriptionData, DescriptionViewerViewModel, SelectedLines};
use crate::user_interface::{MainWindowUserInterface, UiShared, error_message, lock_shared};
use crate::{SharedController, lock_controller};
use pp_core::bitmap_creation::BitmapCreationSettings;
use pp_core::controller::map_crop::MapCropSummary;
use pp_core::controller::{Controller, ControllerError, ControllerResult, DragAction, Pane, PrintAreaKind};
use pp_core::core_map_util::MapFileValidator;
use pp_core::course_obj::{MousePointerShape, PredefinedMousePointerShape};
use pp_core::course_pdf::CoursePdfSettings;
use pp_core::course_printing::CoursePrintSettings;
use pp_core::description_printing::DescriptionPrintSettings;
use pp_core::dialog_settings::{LiveloxCreationSettings, RouteGadgetCreationSettings};
use pp_core::event_db::MapType;
use pp_core::event_db::{ControlPoint, Course, MapCropShape};
use pp_core::export_kml::ExportKmlSettings;
use pp_core::geometry::{PointF, RectangleF};
use pp_core::gpx_file::GpxCreationSettings;
use pp_core::highlights::MapViewerHighlight;
use pp_core::map_display::MapDisplay;
use pp_core::map_quality;
use pp_core::map_viewport_controller::{MapAreaShowMode, MapViewportController};
use pp_core::misc_text;
use pp_core::object_store::Id;
use pp_core::ocad_creation::OcadCreationSettings;
use pp_core::printing_abstractions::PrintingPaperSizeWithMargins;
use pp_core::punch_printing::CorePunchPrintSettings;
use pp_core::route_choice::{self, RouteSummary};
use pp_core::selection_describer::TextPart;
use pp_core::services::{NonModalDialog, Services};
use pp_core::symbol_db::{Symbol, SymbolDB};
use pp_core::user_settings::UserSettings;
use pp_graphics::version_number;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The lower and upper zoom of the zoom slider (`zoomSliderMin`, `zoomSliderMax`).
const ZOOM_SLIDER_MIN: f32 = 0.25;
const ZOOM_SLIDER_MAX: f32 = 10.0;

/// A tooltip of a map viewer (`ToolTipDescription`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolTipDescription {
    /// The title.
    pub title: String,
    /// The text.
    pub text: String,
}

/// The modifier of a prerelease version without its number, "Beta" for 4.0.0.220 (`Util.PrereleaseModifier`
/// with `stripNumber`); empty for a stable version.
fn prerelease_modifier_stripped(version: &str) -> String {
    let revision: i64 = version.split('.').nth(3).and_then(|r| r.parse().ok()).unwrap_or(500);
    let format = if revision >= 500 {
        ""
    } else if revision >= 300 {
        "RC {0}"
    } else if revision >= 200 {
        "Beta {0}"
    } else if revision >= 100 {
        "Alpha {0}"
    } else {
        " ({0})"
    };
    format.replace("{0}", "").trim().replace("  ", " ")
}

/// An owned dialog, shared with the closure that closes it.
pub(crate) type OwnedDialogSlot = Arc<Mutex<Option<Box<dyn NonModalDialog>>>>;

/// The main window (`MainWindowViewModel`).
pub struct MainWindowViewModel {
    pub(crate) controller: Option<SharedController>,
    pub(crate) services: Services,
    pub(crate) ui_shared: Arc<Mutex<UiShared>>,
    pub(crate) symbol_db: Option<Arc<SymbolDB>>,
    /// The culture of the program (the current culture of C#), for the reports and the default paper.
    pub(crate) culture: String,
    change_num: i64,
    updating_tabs: bool,
    hide_print_area: bool,
    check_for_updated_map_file: bool,
    /// The map display of the controller has been set up (`MapDisplay != controller.MapDisplay` in C#).
    map_display_attached: bool,
    /// The errors already shown to the user (see [`MainWindowViewModel::report_error`]).
    reported_errors: HashSet<String>,

    // Settings remembered across invocations of the export and printing dialogs; the export ones are reset when
    // a new map file is loaded.
    pub(crate) ocad_creation_settings_previous: Option<OcadCreationSettings>,
    /// The user was told that the Roboto fonts are not installed.
    pub(crate) roboto_fonts_told: bool,
    pub(crate) bitmap_creation_settings_previous: Option<BitmapCreationSettings>,
    pub(crate) gpx_creation_settings_previous: Option<GpxCreationSettings>,
    pub(crate) export_kml_settings_previous: Option<ExportKmlSettings>,
    pub(crate) route_gadget_creation_settings_previous: Option<RouteGadgetCreationSettings>,
    /// The settings of the last files for Livelox.
    pub(crate) livelox_creation_settings_previous: Option<LiveloxCreationSettings>,
    pub(crate) course_pdf_settings: Option<CoursePdfSettings>,
    pub(crate) desc_print_settings: Option<DescriptionPrintSettings>,
    pub(crate) desc_paper_size_with_margins: Option<PrintingPaperSizeWithMargins>,
    pub(crate) punch_print_settings: Option<CorePunchPrintSettings>,
    pub(crate) punch_paper_size_with_margins: Option<PrintingPaperSizeWithMargins>,
    pub(crate) course_print_settings: Option<CoursePrintSettings>,
    /// The owned window of "set print area" while it is open; polled at idle time (`await dialog.ClosedTask`).
    pub(crate) print_area_dialog: Option<OwnedDialogSlot>,
    /// The owned window of "move all controls" while it is open.
    pub(crate) select_locations_dialog: Mutex<Option<Box<dyn NonModalDialog>>>,

    /// The title of the window (`WindowTitle`).
    pub window_title: String,
    /// The highlights of the map (`MapHighlights`).
    pub map_highlights: Option<Vec<Arc<dyn MapViewerHighlight>>>,
    /// The text shown next to the pointer while an item is resized or turned (its size or angle).
    pub map_drag_badge: Option<String>,
    /// The tooltip of the map (`MapViewerToolTip`).
    pub map_viewer_tool_tip: Option<ToolTipDescription>,
    /// The map display of the topology view (`TopologyMapDisplay`).
    pub topology_map_display: Option<MapDisplay>,
    /// The highlights of the topology view (`TopologyHighlights`).
    pub topology_highlights: Option<Vec<Arc<dyn MapViewerHighlight>>>,
    /// The tooltip of the topology view (`TopologyToolTip`).
    pub topology_tool_tip: Option<ToolTipDescription>,
    /// Requests to the main map viewer to show an area (`MapViewport`).
    pub map_viewport: MapViewportController,
    /// Requests to the topology viewer (`TopologyViewport`).
    pub topology_viewport: MapViewportController,
    /// `DescriptionViewerViewModel`.
    pub description_viewer: DescriptionViewerViewModel,
    /// `CoursePartBannerViewModel`.
    pub course_part_banner: CoursePartBannerViewModel,
    /// The topology view is shown in the left column (`ShowTopology`).
    pub show_topology: bool,
    /// The topology view can be chosen (`EnableTopology`).
    pub enable_topology: bool,
    /// The route choice panel is shown in the left column (instead of the descriptions or the topology).
    pub show_routes: bool,
    /// The route choices of the active course or part, measured, for the route choice panel; `None` for the all
    /// controls view and for score courses.
    pub route_summary: Option<RouteSummary>,
    /// The selected route choice line as (start control, end control, route index).
    pub selected_route: Option<(Id<ControlPoint>, Id<ControlPoint>, usize)>,
    /// The map panel (the crop of the map) is shown in the left column; the map outside the crop is veiled
    /// instead of hidden while it is shown.
    pub show_map_panel: bool,
    /// The crops of the active course or part, for the map panel.
    pub map_crop_summary: MapCropSummary,
    /// The names of the course tabs (`TabNames`).
    pub tab_names: Vec<String>,
    /// The selected tab (`SelectedTabIndex`).
    pub selected_tab_index: i32,
    /// The description of the selected object (`SelectedObjectDescription`).
    pub selected_object_description: Vec<TextPart>,
    /// The position and size of the selected item, for the fields of the selection panel.
    pub selected_item_geometry: Option<pp_core::controller::item_geometry::ItemGeometry>,
    /// The picture of the selected item, when it is an image (for the crop of the image).
    pub selected_image: Option<std::sync::Arc<pp_core::event_db::EmbeddedImage>>,
    /// The number of items selected together (0 when one item or none is selected).
    pub selected_item_count: usize,
    /// The zoom of the main map (`MapZoomFactor`).
    pub map_zoom_factor: f32,
    /// The mouse location in the map (`MouseLocationInMap`).
    pub mouse_location_in_map: Option<PointF>,
    /// The size of a physical pixel in map units (`MapViewerPixelSize`).
    pub map_viewer_pixel_size: f32,
    /// `StatusBarText`.
    pub status_bar_text: String,
    /// `MapMousePointerShape`.
    pub map_mouse_pointer_shape: MousePointerShape,
    /// `TopologyMousePointerShape`.
    pub topology_mouse_pointer_shape: MousePointerShape,
    /// `UndoCommandName`.
    pub undo_command_name: String,
    /// `UndoToolTip`.
    pub undo_tool_tip: String,
    /// `RedoCommandName`.
    pub redo_command_name: String,
    /// `RedoToolTip`.
    pub redo_tool_tip: String,
    /// `CreateOcadFilesCommandName`.
    pub create_ocad_files_command_name: String,
    /// The state of the menus and toolbar (`UpdateMenusToolbarButtons`).
    pub menu: crate::main_window_commands::MenuState,
    /// The main window asked to show the initial screen again (`ReloadInitialScreenRequested`).
    pub reload_initial_screen_requested: bool,
    /// The main window asked to close (`ExitRequested`).
    pub exit_requested: bool,
    /// The user asked to check for updates (`CheckForUpdatesCommand`); the application runs the check and resets it.
    pub check_for_updates_requested: bool,
}

impl MainWindowViewModel {
    /// A main window without controller (the design mode of C#: every method does nothing).
    pub fn without_controller(services: Services) -> MainWindowViewModel {
        MainWindowViewModel {
            controller: None,
            services,
            ui_shared: Arc::new(Mutex::new(UiShared::default())),
            symbol_db: None,
            culture: "en-US".to_string(),
            change_num: 0,
            updating_tabs: false,
            hide_print_area: false,
            check_for_updated_map_file: false,
            map_display_attached: false,
            reported_errors: HashSet::new(),
            ocad_creation_settings_previous: None,
            roboto_fonts_told: false,
            bitmap_creation_settings_previous: None,
            gpx_creation_settings_previous: None,
            export_kml_settings_previous: None,
            route_gadget_creation_settings_previous: None,
            livelox_creation_settings_previous: None,
            course_pdf_settings: None,
            desc_print_settings: None,
            desc_paper_size_with_margins: None,
            punch_print_settings: None,
            punch_paper_size_with_margins: None,
            course_print_settings: None,
            print_area_dialog: None,
            select_locations_dialog: Mutex::new(None),
            window_title: misc_text::APP_TITLE().to_string(),
            map_highlights: None,
            map_drag_badge: None,
            map_viewer_tool_tip: None,
            topology_map_display: None,
            topology_highlights: None,
            topology_tool_tip: None,
            map_viewport: MapViewportController::new(),
            topology_viewport: MapViewportController::new(),
            description_viewer: DescriptionViewerViewModel::default(),
            course_part_banner: CoursePartBannerViewModel::new(),
            show_topology: false,
            enable_topology: false,
            show_routes: false,
            route_summary: None,
            selected_route: None,
            show_map_panel: false,
            map_crop_summary: MapCropSummary::default(),
            tab_names: Vec::new(),
            selected_tab_index: 0,
            selected_object_description: Vec::new(),
            selected_item_geometry: None,
            selected_image: None,
            selected_item_count: 0,
            map_zoom_factor: 0.0,
            mouse_location_in_map: None,
            map_viewer_pixel_size: 0.0,
            status_bar_text: String::new(),
            map_mouse_pointer_shape: MousePointerShape::new(PredefinedMousePointerShape::Arrow),
            topology_mouse_pointer_shape: MousePointerShape::new(PredefinedMousePointerShape::Arrow),
            undo_command_name: crate::ui_text::UNDO_WITH_SHORTCUT().to_string(),
            undo_tool_tip: crate::ui_text::UNDO().to_string(),
            redo_command_name: crate::ui_text::REDO_WITH_SHORTCUT().to_string(),
            redo_tool_tip: crate::ui_text::REDO().to_string(),
            create_ocad_files_command_name: String::new(),
            menu: crate::main_window_commands::MenuState::new(),
            reload_initial_screen_requested: false,
            exit_requested: false,
            check_for_updates_requested: false,
        }
    }

    /// Creates the main window and its controller (the creation of `Controller` with the main window as its
    /// `IUserInterface`, then `Initialize`).
    pub fn new(services: Services, culture: &str) -> ControllerResult<MainWindowViewModel> {
        let mut vm = MainWindowViewModel::without_controller(services.clone());
        vm.culture = culture.to_string();
        let ui = MainWindowUserInterface::new(
            services.dialog_service.clone(),
            MapFileValidator::new(services.map.clone()),
            Arc::clone(&vm.ui_shared),
        );
        let controller = Controller::new(Box::new(ui), services.clone(), culture)?;
        let symbol_db = Arc::clone(controller.symbol_db());
        vm.initialize(Arc::new(Mutex::new(controller)), symbol_db);
        Ok(vm)
    }

    /// Connects the controller and the symbol database to the main window and its parts (`Initialize`).
    pub fn initialize(&mut self, controller: SharedController, symbol_db: Arc<SymbolDB>) {
        let cache = SymbolImageCache::new(Arc::clone(&self.services.map.bitmap_graphics_target_provider));
        self.description_viewer.set_symbol_db(&symbol_db, cache);
        self.controller = Some(controller);
        self.symbol_db = Some(symbol_db);
    }

    /// The map display of the controller has been set up.
    pub(crate) fn map_display_attached_flag(&self) -> bool {
        self.map_display_attached
    }

    /// The controller (`Controller`).
    pub fn controller(&self) -> Option<&SharedController> {
        self.controller.as_ref()
    }

    /// The services.
    pub fn services(&self) -> &Services {
        &self.services
    }

    /// The state shared with the user interface of the controller.
    pub fn ui_shared(&self) -> &Arc<Mutex<UiShared>> {
        &self.ui_shared
    }

    /// Releases the controller (`ReleaseController`).
    pub fn release_controller(&mut self) {
        self.controller = None;
    }

    /// Shows a map rectangle as fully as possible (`ShowMapRectangle`).
    pub(crate) fn show_map_rectangle(&self, rectangle: RectangleF) {
        self.map_viewport.show_area(MapAreaShowMode::FitRectangle, rectangle);
    }

    /// Scrolls a map rectangle into view (`ScrollMapRectangleIntoView`).
    pub(crate) fn scroll_map_rectangle_into_view(&self, rectangle: RectangleF) {
        self.map_viewport.show_area(MapAreaShowMode::ScrollIntoView, rectangle);
    }

    /// The left column shows the descriptions (`ShowDescriptions`).
    pub fn show_descriptions(&self) -> bool {
        !self.show_topology && !self.show_routes && !self.show_map_panel
    }

    /// Shows the descriptions in the left column (`ShowDescriptions` setter).
    pub fn set_show_descriptions(&mut self, value: bool) -> ControllerResult<()> {
        if value {
            self.set_show_topology(false)?;
            self.show_routes = false;
            self.set_show_map_panel(false)?;
        }
        Ok(())
    }

    /// Shows the route choice panel in the left column, or the descriptions again.
    pub fn set_show_routes(&mut self, value: bool) -> ControllerResult<()> {
        if value {
            self.set_show_topology(false)?;
            self.set_show_map_panel(false)?;
        }
        self.show_routes = value;
        Ok(())
    }

    /// Shows the map panel (the crop of the map) in the left column, or the descriptions again. Hiding it
    /// cancels the editing of a crop.
    pub fn set_show_map_panel(&mut self, value: bool) -> ControllerResult<()> {
        if value {
            self.set_show_topology(false)?;
            self.show_routes = false;
        } else if self.show_map_panel {
            self.cancel_edit_map_crop();
        }
        if self.show_map_panel != value {
            self.show_map_panel = value;
            if let Some(shared) = &self.controller {
                lock_controller(shared).force_change_update(false);
            }
        }
        Ok(())
    }

    /// Runs a command of the crop of the map on the controller.
    fn with_map_crop(&mut self, f: impl FnOnce(&mut Controller) -> ControllerResult<()>) -> ControllerResult<()> {
        match self.controller.clone() {
            Some(shared) => f(&mut lock_controller(&shared)),
            None => Ok(()),
        }
    }

    /// Starts editing the crop of a level with a shape, and brings it into view.
    pub fn begin_edit_map_crop(&mut self, kind: PrintAreaKind, shape: MapCropShape) -> ControllerResult<()> {
        let mut bounds = None;
        self.with_map_crop(|c| {
            c.begin_edit_map_crop(kind, shape)?;
            bounds = c.editing_map_crop().map(|crop| crop.bounds());
            c.force_change_update(false);
            Ok(())
        })?;
        if let Some(bounds) = bounds {
            self.scroll_map_rectangle_into_view(bounds);
        }
        Ok(())
    }

    /// Saves the crop being edited.
    pub fn apply_map_crop(&mut self) -> ControllerResult<()> {
        self.with_map_crop(Controller::end_edit_map_crop)
    }

    /// Stops editing the crop without saving it.
    pub fn cancel_edit_map_crop(&mut self) {
        let _ = self.with_map_crop(|c| {
            c.cancel_edit_map_crop();
            c.force_change_update(false);
            Ok(())
        });
    }

    /// Switches the crop of a level off (the whole map shows) or on again.
    pub fn set_map_crop_enabled(&mut self, kind: PrintAreaKind, enabled: bool) -> ControllerResult<()> {
        self.with_map_crop(|c| c.set_map_crop_enabled(kind, enabled))
    }

    /// Gives an item a new position, size and angle, typed in the selection panel (one command that can be undone).
    pub fn set_item_geometry(
        &mut self,
        geometry: pp_core::controller::item_geometry::ItemGeometry,
    ) -> ControllerResult<()> {
        let Some(shared) = &self.controller else { return Ok(()) };
        let g = geometry;
        lock_controller(shared).set_item_geometry(g.special_id, g.left, g.top, g.width, g.height, g.angle)
    }

    /// Crops the selected image (one command that can be undone): `image` is the cropped picture and `crop` the part of
    /// the old picture taken away on each side (left, top, right, bottom), as fractions.
    pub fn crop_image(
        &mut self,
        special_id: pp_core::object_store::Id<pp_core::event_db::Special>,
        image: pp_core::event_db::EmbeddedImage,
        crop: [f32; 4],
    ) -> ControllerResult<()> {
        let Some(shared) = &self.controller else { return Ok(()) };
        lock_controller(shared).crop_image(special_id, image, crop)
    }

    /// Shows the selected item only on the course of the active tab (and on the all controls view).
    pub fn show_selected_only_in_current_course(&mut self) -> ControllerResult<()> {
        let Some(shared) = &self.controller else { return Ok(()) };
        lock_controller(shared).show_special_only_in_current_course()
    }

    /// Tells the controller whether the Alt key is held, before mouse events: with it, dragging does not snap
    /// to the guides.
    pub fn set_alt_held(&mut self, held: bool) {
        if let Some(shared) = &self.controller {
            lock_controller(shared).set_alt_held(held);
        }
    }

    /// Tells the controller whether the Shift key is held, before mouse events.
    pub fn set_shift_held(&mut self, held: bool) {
        if let Some(shared) = &self.controller {
            lock_controller(shared).set_shift_held(held);
        }
    }

    /// Sets whether the handles of rectangles and ellipses keep their proportions (the «Keep proportions» box).
    pub fn set_keep_proportions(&mut self, keep: bool) -> ControllerResult<()> {
        let Some(shared) = &self.controller else { return Ok(()) };
        let mut controller = lock_controller(shared);
        controller.set_keep_proportions(keep);
        self.selected_item_geometry = controller.selected_item_geometry()?;
        Ok(())
    }

    /// Removes the crop of a level: the course or part uses the crop of the level above.
    pub fn remove_map_crop(&mut self, kind: PrintAreaKind) -> ControllerResult<()> {
        self.with_map_crop(|c| c.set_map_crop(kind, None))
    }

    /// Gives a level the crop of another course.
    pub fn copy_map_crop_from(&mut self, kind: PrintAreaKind, source: Id<Course>) -> ControllerResult<()> {
        self.with_map_crop(|c| c.copy_map_crop_from(kind, source))
    }

    /// Makes the print area of a level the rectangle around its crop.
    pub fn fit_print_area_to_map_crop(&mut self, kind: PrintAreaKind) -> ControllerResult<()> {
        self.with_map_crop(|c| c.fit_print_area_to_map_crop(kind))
    }

    /// Clips the map of the active course to its crop (the crop being edited while one is), veiled instead of
    /// hidden while the map panel is shown or a crop is edited, and refreshes the summary of the map panel.
    fn update_map_crop(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.controller.clone() else {
            return Ok(());
        };
        let mut controller = lock_controller(&shared);
        self.map_crop_summary = controller.map_crop_summary()?;
        if !self.map_display_attached {
            return Ok(());
        }
        let editing = controller.editing_map_crop();
        let polygon = match &editing {
            Some(crop) => crop.clip_polygon().map(<[_]>::to_vec),
            None => controller.active_map_crop_polygon()?,
        };
        // Outside the crop the map is white on screen, as on paper; only while the crop is drawn or adjusted is it
        // shown faded, to see where the outline goes.
        let veiled = editing.is_some();
        let display = controller.map_display_mut();
        display.set_map_crop(polygon);
        display.set_map_crop_veiled(veiled);
        Ok(())
    }

    /// Marks a route as the best (chosen) route of its leg, or, with `None`, lets the shortest route be the best.
    pub fn set_best_route(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        index: Option<usize>,
    ) -> ControllerResult<()> {
        if let Some(shared) = self.controller.clone() {
            lock_controller(&shared).set_best_route(control_id1, control_id2, index)?;
        }
        Ok(())
    }

    /// Deletes a route choice line, as one undo command.
    pub fn delete_route(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        index: usize,
    ) -> ControllerResult<()> {
        if let Some(shared) = self.controller.clone() {
            let mut controller = lock_controller(&shared);
            controller.set_selected_route(Some((control_id1, control_id2, index)));
            controller.delete_selected_route()?;
        }
        Ok(())
    }

    /// Selects a route choice line, shows the route choice lines and brings the route into view.
    pub fn select_route(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        index: usize,
    ) -> ControllerResult<()> {
        let Some(shared) = self.controller.clone() else {
            return Ok(());
        };
        let path = {
            let mut controller = lock_controller(&shared);
            controller.set_show_route_choices(true);
            // The route alone is selected, so that Delete removes it.
            controller.clear_selection();
            controller.set_selected_route(Some((control_id1, control_id2, index)));
            route_choice::leg_route_choices(controller.event_db(), control_id1, control_id2)?
                .and_then(|leg| leg.routes.into_iter().nth(index))
                .map(|r| r.path)
        };
        if let Some(path) = path
            && let Some(bounds) = bounds_of(&path)
        {
            self.scroll_map_rectangle_into_view(bounds);
        }
        Ok(())
    }

    /// Shows or hides the topology view (`OnShowTopologyChanged`).
    pub fn set_show_topology(&mut self, value: bool) -> ControllerResult<()> {
        if value {
            self.show_routes = false;
            if self.show_map_panel {
                self.cancel_edit_map_crop();
                self.show_map_panel = false;
            }
        }
        if self.show_topology == value {
            return Ok(());
        }
        self.show_topology = value;
        Ok(())
    }

    /// Draws the route choice lines of the active course over the map while they are shown.
    fn update_route_overlay(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.controller.clone() else {
            return Ok(());
        };
        if !self.map_display_attached {
            return Ok(());
        }
        let mut controller = lock_controller(&shared);
        let lines = controller.route_overlay_lines()?;
        controller.map_display_mut().set_route_overlay(lines);
        Ok(())
    }

    /// The route choices of the active course for the route choice panel.
    fn update_route_summary(&mut self) -> ControllerResult<()> {
        (self.route_summary, self.selected_route) = match self.controller.clone() {
            Some(shared) => {
                let mut controller = lock_controller(&shared);
                (controller.active_route_summary()?, controller.selected_route())
            }
            None => (None, None),
        };
        Ok(())
    }

    /// The zoom slider, from 0 to 100 on a logarithmic scale of the zoom (`ZoomSliderValue`).
    pub fn zoom_slider_value(&self) -> f32 {
        let value = ((f64::from(self.map_zoom_factor).log10() - f64::from(ZOOM_SLIDER_MIN).log10())
            * (100.0 / (f64::from(ZOOM_SLIDER_MAX).log10() - f64::from(ZOOM_SLIDER_MIN).log10())))
            as f32;
        value.clamp(0.0, 100.0)
    }

    /// Sets the zoom from the slider (`ZoomSliderValue` setter).
    pub fn set_zoom_slider_value(&mut self, value: f32) {
        let new_zoom_factor = 10f64.powf(
            f64::from(value / 100.0) * (f64::from(ZOOM_SLIDER_MAX).log10() - f64::from(ZOOM_SLIDER_MIN).log10())
                + f64::from(ZOOM_SLIDER_MIN).log10(),
        ) as f32;
        if new_zoom_factor == 0.0
            || (f64::from(self.map_zoom_factor / new_zoom_factor) - 1.0).abs() > f64::from(0.0001f32)
        {
            self.map_zoom_factor = new_zoom_factor;
        }
    }

    /// The mouse location for the status bar, " X:12.5   Y:3.0   " (`StatusBarLocationDisplay`).
    pub fn status_bar_location_display(&self) -> String {
        match self.mouse_location_in_map {
            Some(location) => format!(
                " X:{:<6} Y:{:<6}",
                pp_core::util::display_number(&pp_dotnet::custom_format::format_f32(location.x, 1, 1)),
                pp_core::util::display_number(&pp_dotnet::custom_format::format_f32(location.y, 1, 1))
            ),
            None => String::new(),
        }
    }

    /// The mouse location in the map, bound from the map viewer (`MouseLocationInMap`).
    pub fn set_mouse_location_in_map(&mut self, location: Option<PointF>) {
        self.mouse_location_in_map = location;
        lock_shared(&self.ui_shared).mouse_location_in_map = location;
    }

    /// The pixel size of the map viewer, bound from it (`MapViewerPixelSize`).
    pub fn set_map_viewer_pixel_size(&mut self, pixel_size: f32) {
        self.map_viewer_pixel_size = pixel_size;
        lock_shared(&self.ui_shared).map_viewer_pixel_size = pixel_size;
    }

    /// The user chose a tab: selects it in the controller, unless the tabs are being updated
    /// (`OnSelectedTabIndexChanged`).
    pub fn set_selected_tab_index(&mut self, value: i32) -> ControllerResult<()> {
        if self.selected_tab_index == value {
            return Ok(());
        }
        self.selected_tab_index = value;
        if let Some(shared) = &self.controller
            && !self.updating_tabs
            && value >= 0
            && (value as usize) < self.tab_names.len()
        {
            lock_controller(shared).select_tab(value as usize)?;
        }
        Ok(())
    }

    /// The main window became active: the map file is checked for changes at the next idle (`WindowActivated`).
    pub fn window_activated(&mut self) {
        if self.controller.is_some() {
            self.check_for_updated_map_file = true;
        }
    }

    /// The controller asked for idle processing since the last call (`QueueIdleEvent`); clears the request.
    pub fn take_idle_event_request(&self) -> bool {
        std::mem::take(&mut lock_shared(&self.ui_shared).idle_event_queued)
    }

    /// Runs the actions that the controller posted (`PostDelayedAction`), on the thread of the interface.
    pub fn run_delayed_actions(&mut self) {
        let Some(shared) = self.controller.clone() else {
            return;
        };
        let actions = std::mem::take(&mut lock_shared(&self.ui_shared).delayed_actions);
        for action in actions {
            let mut controller = lock_controller(&shared);
            action(controller.ui());
        }
    }

    /// Shows to the user an error returned by a command (`from_command`, each time) or by the update of the window (once
    /// for each distinct error, since it comes back with every input). The message box is shown from a thread of its
    /// own, so that the caller (the worker of the interface) does not wait for it. True when the error had not been
    /// shown yet.
    pub fn report_error(&mut self, error: &ControllerError, from_command: bool) -> bool {
        let message = error.to_string();
        let first = self.reported_errors.insert(message.clone());
        if !first && !from_command {
            return false;
        }
        if let Some(service) = self.services.dialog_service.clone() {
            std::thread::spawn(move || error_message(Some(&service), &message));
        }
        first
    }

    /// Updates the state of the window after input has been processed (`UpdateStateOnIdle`). Also runs what
    /// the asynchronous code of C# does when a task completes: the requests of the user interface of the
    /// controller (show the topology view, delayed actions) and the end of the "set print area" window.
    ///
    /// A part that fails does not stop the others, so that the rest of the window shows the current state; the first
    /// error is returned at the end.
    pub fn update_state_on_idle(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.controller.clone() else {
            return Ok(());
        };

        self.poll_owned_dialogs();
        self.run_delayed_actions();
        if std::mem::take(&mut lock_shared(&self.ui_shared).show_topology_requested) {
            self.set_show_topology(true)?; // ShowTopologyView.
        }

        let mut first_error = None;
        let mut check = |result: ControllerResult<()>| {
            if let Err(e) = result
                && first_error.is_none()
            {
                first_error = Some(e);
            }
        };
        check(self.update_menus_toolbar_buttons()); // This needs updating even if other things haven't changed.
        self.update_status_text();

        let changed = lock_controller(&shared).has_state_changed(&mut self.change_num);
        if changed {
            self.update_window_title();
            check(self.update_map_file());
            check(self.update_tabs());
            check(self.update_course());
            check(self.update_description());
            check(self.update_selection());
            check(self.update_selection_panel());
            self.update_highlight();
            check(self.course_part_banner.update_part_banner(&mut lock_controller(&shared)));
            check(self.update_print_area());
            check(self.update_topology());
            self.update_topology_highlight();
            check(self.update_route_overlay());
            check(self.update_route_summary());
            check(self.update_map_crop());
            self.update_custom_symbol_text();

            // Warn about non-renderable objects and missing fonts: the controller reports each list only once
            // per map file.
            self.check_for_non_renderable_objects(true, false);
            check(self.check_for_missing_fonts());
        }

        if self.check_for_updated_map_file {
            self.check_for_updated_map_file = false;
            lock_controller(&shared).check_for_changed_map_file();
        }
        first_error.map_or(Ok(()), Err)
    }

    /// The end of the owned windows: "set print area" (the code after `await dialog.ClosedTask` in
    /// `SetPrintArea`) and "move all controls".
    fn poll_owned_dialogs(&mut self) {
        if let Some(dialog) = &self.print_area_dialog {
            let closed =
                dialog.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_none_or(|d| d.is_closed());
            if closed {
                self.print_area_dialog = None;
                self.set_hide_print_area(false);
                self.menu.setting_print_area = false;
            }
        }
        let mut locations = self.select_locations_dialog.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if locations.as_ref().is_some_and(|d| d.is_closed()) {
            *locations = None;
        }
    }

    fn update_status_text(&mut self) {
        if let Some(shared) = &self.controller {
            self.status_bar_text = lock_controller(shared).status_text();
        }
    }

    fn update_window_title(&mut self) {
        let Some(shared) = &self.controller else {
            return;
        };
        let mut app_name = misc_text::APP_TITLE().to_string();
        let modifier = prerelease_modifier_stripped(version_number::CURRENT);
        if !modifier.is_empty() {
            app_name += &format!(" {modifier}");
        }
        let file_name = lock_controller(shared).file_name().map(str::to_string).unwrap_or_default();
        let stem = Path::new(&file_name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.window_title = format!("{stem} - {app_name}");
    }

    fn update_map_file(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.controller.clone() else {
            return Ok(());
        };
        let mut controller = lock_controller(&shared);
        if !self.map_display_attached {
            self.map_display_attached = true;
            let settings = UserSettings::current();
            let display = controller.map_display_mut();
            display.set_map_intensity(settings.map_intensity);
            display.set_anti_alias(map_quality::anti_alias(map_quality::from_settings(&settings)));
            controller.set_show_all_controls(settings.view_all_controls)?;
            self.show_map_rectangle(controller.map_display().map_bounds());
        }

        let map_type = controller.map_type();
        let map_file_name = controller.map_file_name();
        let dpi_changed = map_type == MapType::Bitmap && controller.map_display().dpi() != controller.map_dpi()?;
        let display = controller.map_display();
        if display.map_type() != map_type || display.file_name().map(str::to_string) != map_file_name || dpi_changed {
            self.map_zoom_factor = 1.0; // used if the map bounds are empty, then this zoom factor is preserved.
            self.show_map_rectangle(display.map_bounds());
            self.ocad_creation_settings_previous = None;
            self.bitmap_creation_settings_previous = None;
            self.gpx_creation_settings_previous = None;
            self.export_kml_settings_previous = None;
            self.route_gadget_creation_settings_previous = None;
            self.livelox_creation_settings_previous = None;
        }

        // The overprint effect and the lower purple layer of the event (the PORTING block of C#).
        let overprint = controller.ocad_overprint_effect();
        if controller.map_display().ocad_overprint_effect() != overprint {
            controller.map_display_mut().set_ocad_overprint_effect(overprint);
        }
        let lower_purple = controller.lower_purple_map_layer();
        if controller.map_display().lower_purple_map_layer() != lower_purple {
            controller.map_display_mut().set_lower_purple_map_layer(lower_purple);
        }

        // What FindMissingMapFile of the user interface reads from the controller.
        let scale = controller.map_scale();
        let dpi = if map_type == MapType::Bitmap { controller.map_dpi()? } else { 0.0 };
        let mut ui = lock_shared(&self.ui_shared);
        ui.map_type = map_type;
        ui.map_scale = scale;
        ui.map_dpi = dpi;
        Ok(())
    }

    fn update_tabs(&mut self) -> ControllerResult<()> {
        self.updating_tabs = true;
        let result = self.update_tabs_core();
        self.updating_tabs = false;
        result
    }

    fn update_tabs_core(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.controller.clone() else {
            return Ok(());
        };
        let mut controller = lock_controller(&shared);
        let tab_names = controller.get_tab_names()?;
        for (i, name) in tab_names.iter().enumerate() {
            if i >= self.tab_names.len() {
                self.tab_names.push(name.clone());
            } else if &self.tab_names[i] != name {
                self.tab_names[i] = name.clone();
            }
        }
        self.tab_names.truncate(tab_names.len());
        self.selected_tab_index = controller.active_tab()? as i32;
        Ok(())
    }

    fn update_course(&mut self) -> ControllerResult<()> {
        let Some(shared) = &self.controller else {
            return Ok(());
        };
        let mut controller = lock_controller(shared);
        // The items being dragged are hidden: their preview shows them where they go.
        let layout = controller.get_display_course_layout()?;
        controller.map_display_mut().set_course(Some(layout))?;
        Ok(())
    }

    fn update_description(&mut self) -> ControllerResult<()> {
        let Some(shared) = &self.controller else {
            return Ok(());
        };
        let mut controller = lock_controller(shared);
        let (description, course_kind, is_course_part, has_custom_length) = controller.get_description()?;
        let symbol_db = Arc::clone(controller.symbol_db());
        self.description_viewer.update_symbol_db(&symbol_db);
        self.symbol_db = Some(symbol_db);
        self.description_viewer.description_data = Some(DescriptionData {
            description,
            course_kind,
            score_column: controller.get_score_column()?,
            is_course_part,
            has_custom_length,
            lang_id: controller.get_description_language(),
        });
        Ok(())
    }

    fn update_selection(&mut self) -> ControllerResult<()> {
        let Some(shared) = &self.controller else {
            return Ok(());
        };
        let (first_line, last_line) = lock_controller(shared).get_highlighted_description_lines()?;
        self.description_viewer.selection = Some(SelectedLines { first_line, last_line });
        Ok(())
    }

    fn update_selection_panel(&mut self) -> ControllerResult<()> {
        if let Some(shared) = &self.controller {
            let mut controller = lock_controller(shared);
            self.selected_object_description = controller.get_selection_description()?;
            let items = controller.selected_specials().len();
            self.selected_item_count = items;
            self.selected_item_geometry = if items >= 2 { None } else { controller.selected_item_geometry()? };
            self.selected_image = match self.selected_item_geometry {
                Some(g) if g.kind == pp_core::event_db::SpecialKind::Image => {
                    controller.event_db().get_special(g.special_id)?.image_bitmap.clone()
                }
                _ => None,
            };
        }
        Ok(())
    }

    fn update_highlight(&mut self) {
        let Some(shared) = &self.controller else {
            return;
        };
        let mut controller = lock_controller(shared);
        self.map_highlights = controller.get_highlights(Pane::Map);
        self.map_drag_badge = controller.drag_badge();
        if controller.scroll_highlight_into_view()
            && let Some(highlights) = &self.map_highlights
            && let Some(first) = highlights.first()
        {
            let mut bounds = first.get_highlight_bounds();
            for highlight in &highlights[1..] {
                bounds = RectangleF::union(bounds, highlight.get_highlight_bounds());
            }
            self.scroll_map_rectangle_into_view(bounds);
        }
    }

    /// The print area is hidden while it is being set (`HidePrintArea`).
    pub fn hide_print_area(&self) -> bool {
        self.hide_print_area
    }

    /// Hides or shows the print area, and forces an update (`HidePrintArea` setter).
    pub fn set_hide_print_area(&mut self, value: bool) {
        self.hide_print_area = value;
        if let Some(shared) = &self.controller {
            lock_controller(shared).force_change_update(true);
        }
    }

    fn update_print_area(&mut self) -> ControllerResult<()> {
        let Some(shared) = &self.controller else {
            return Ok(());
        };
        if !self.map_display_attached {
            return Ok(());
        }
        let mut controller = lock_controller(shared);
        if self.hide_print_area || !UserSettings::current().show_print_area {
            controller.map_display_mut().set_print_area(None);
        } else {
            let rect = controller.get_current_print_area_rectangle_of_kind(PrintAreaKind::OnePart)?;
            controller.map_display_mut().set_print_area(Some(rect));
        }
        Ok(())
    }

    fn update_topology(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.controller.clone() else {
            return Ok(());
        };
        if self.topology_map_display.is_none() {
            let mut display = MapDisplay::new(self.services.map.clone());
            // No map file: setting the type None cannot fail.
            let _ = display.set_map_file(MapType::None, "");
            display.set_anti_alias(true);
            display.set_printing(false);
            self.topology_map_display = Some(display);
        }
        let layout = lock_controller(&shared).get_topology_layout()?;
        if let Some(display) = &mut self.topology_map_display {
            display.set_course(layout.clone())?;
        }
        if layout.is_none() {
            self.set_show_topology(false)?;
            self.enable_topology = false;
        } else {
            self.enable_topology = true;
        }
        Ok(())
    }

    fn update_topology_highlight(&mut self) {
        if let Some(shared) = &self.controller {
            self.topology_highlights = lock_controller(shared).get_highlights(Pane::Topology);
        }
    }

    fn update_custom_symbol_text(&mut self) {
        let (Some(shared), Some(symbol_db)) = (&self.controller, &self.symbol_db) else {
            return;
        };
        let controller = lock_controller(shared);
        let (custom_symbol_text, _custom_symbol_key) = controller.get_custom_symbol_text();
        let lang_id = controller.get_description_language();
        let mut symbol_text_dict = HashMap::new();
        for (key, texts) in custom_symbol_text.iter() {
            if Symbol::contains_language(texts, &lang_id) {
                let text = Symbol::get_best_symbol_text(symbol_db, texts, &lang_id, false, "", "").unwrap_or_default();
                symbol_text_dict.insert(key.clone(), text);
            }
        }
        self.description_viewer.custom_symbol_text = symbol_text_dict;
    }

    // ---------------------------------------------------------------------------------------------------------
    // Mouse events of the map and of the topology view
    // ---------------------------------------------------------------------------------------------------------

    fn viewer_mouse_move(&mut self, pane: Pane, location: Option<PointF>, pixel_size: f32) {
        let show_tool_tips = self.menu.show_tool_tips;
        let mut tool_tip = None;
        let mut shape = None;
        if let (Some(location), Some(shared)) = (location, &self.controller) {
            let mut controller = lock_controller(shared);
            controller.mouse_moved(pane, location, pixel_size);
            shape = Some(controller.get_mouse_cursor(pane, location, pixel_size));
            if show_tool_tips && let Some((tip_text, title_text)) = controller.get_tool_tip(pane, location, pixel_size)
            {
                tool_tip = Some(ToolTipDescription { title: title_text, text: tip_text });
            }
        }
        match pane {
            Pane::Map => {
                self.map_viewer_tool_tip = tool_tip;
                if let Some(shape) = shape {
                    self.map_mouse_pointer_shape = shape;
                }
            }
            Pane::Topology => {
                self.topology_tool_tip = tool_tip;
                if let Some(shape) = shape {
                    self.topology_mouse_pointer_shape = shape;
                }
            }
        }
    }

    fn with_controller<R>(&self, default: R, f: impl FnOnce(&mut Controller) -> R) -> R {
        match &self.controller {
            Some(shared) => f(&mut lock_controller(shared)),
            None => default,
        }
    }

    /// `MapViewerMouseMove`.
    pub fn map_viewer_mouse_move(&mut self, location: Option<PointF>, pixel_size: f32) {
        self.viewer_mouse_move(Pane::Map, location, pixel_size);
    }

    /// `MapViewerLeftButtonDown`.
    pub fn map_viewer_left_button_down(&self, location: PointF, pixel_size: f32) -> DragAction {
        self.with_controller(DragAction::None, |c| c.left_button_down(Pane::Map, location, pixel_size))
    }

    /// `MapViewerRightButtonDown`.
    pub fn map_viewer_right_button_down(&self, location: PointF, pixel_size: f32) -> DragAction {
        self.with_controller(DragAction::None, |c| c.right_button_down(Pane::Map, location, pixel_size))
    }

    /// `MapViewerMiddleButtonDoubleClick`.
    pub fn map_viewer_middle_button_double_click(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.middle_button_double_click(Pane::Map, location, pixel_size));
    }

    /// `MapViewerLeftButtonUp`.
    pub fn map_viewer_left_button_up(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_up(Pane::Map, location, pixel_size));
    }

    /// `MapViewerRightButtonUp`.
    pub fn map_viewer_right_button_up(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_up(Pane::Map, location, pixel_size));
    }

    /// `MapViewerLeftButtonClick`.
    pub fn map_viewer_left_button_click(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_click(Pane::Map, location, pixel_size));
    }

    /// `MapViewerRightButtonClick`.
    pub fn map_viewer_right_button_click(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_click(Pane::Map, location, pixel_size));
    }

    /// `MapViewerLeftButtonDrag`.
    pub fn map_viewer_left_button_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_drag(Pane::Map, location, location_start, pixel_size));
    }

    /// `MapViewerRightButtonDrag`.
    pub fn map_viewer_right_button_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_drag(Pane::Map, location, location_start, pixel_size));
    }

    /// `MapViewerLeftButtonEndDrag`.
    pub fn map_viewer_left_button_end_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_end_drag(Pane::Map, location, location_start, pixel_size));
    }

    /// `MapViewerRightButtonEndDrag`.
    pub fn map_viewer_right_button_end_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_end_drag(Pane::Map, location, location_start, pixel_size));
    }

    /// `MapViewerLeftButtonCancelDrag`.
    pub fn map_viewer_left_button_cancel_drag(&self) {
        self.with_controller((), |c| c.left_button_cancel_drag(Pane::Map));
    }

    /// `MapViewerRightButtonCancelDrag`.
    pub fn map_viewer_right_button_cancel_drag(&self) {
        self.with_controller((), |c| c.right_button_cancel_drag(Pane::Map));
    }

    /// `TopologyViewerMouseMove`.
    pub fn topology_viewer_mouse_move(&mut self, location: Option<PointF>, pixel_size: f32) {
        self.viewer_mouse_move(Pane::Topology, location, pixel_size);
    }

    /// `TopologyViewerLeftButtonDown`.
    pub fn topology_viewer_left_button_down(&self, location: PointF, pixel_size: f32) -> DragAction {
        self.with_controller(DragAction::None, |c| c.left_button_down(Pane::Topology, location, pixel_size))
    }

    /// `TopologyViewerRightButtonDown`.
    pub fn topology_viewer_right_button_down(&self, location: PointF, pixel_size: f32) -> DragAction {
        self.with_controller(DragAction::None, |c| c.right_button_down(Pane::Topology, location, pixel_size))
    }

    /// `TopologyViewerLeftButtonUp`.
    pub fn topology_viewer_left_button_up(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_up(Pane::Topology, location, pixel_size));
    }

    /// `TopologyViewerRightButtonUp`.
    pub fn topology_viewer_right_button_up(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_up(Pane::Topology, location, pixel_size));
    }

    /// `TopologyViewerLeftButtonClick`.
    pub fn topology_viewer_left_button_click(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_click(Pane::Topology, location, pixel_size));
    }

    /// `TopologyViewerRightButtonClick`.
    pub fn topology_viewer_right_button_click(&self, location: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_click(Pane::Topology, location, pixel_size));
    }

    /// `TopologyViewerLeftButtonDrag`.
    pub fn topology_viewer_left_button_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_drag(Pane::Topology, location, location_start, pixel_size));
    }

    /// `TopologyViewerRightButtonDrag`.
    pub fn topology_viewer_right_button_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_drag(Pane::Topology, location, location_start, pixel_size));
    }

    /// `TopologyViewerLeftButtonEndDrag`.
    pub fn topology_viewer_left_button_end_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.left_button_end_drag(Pane::Topology, location, location_start, pixel_size));
    }

    /// `TopologyViewerRightButtonEndDrag`.
    pub fn topology_viewer_right_button_end_drag(&self, location: PointF, location_start: PointF, pixel_size: f32) {
        self.with_controller((), |c| c.right_button_end_drag(Pane::Topology, location, location_start, pixel_size));
    }

    /// `TopologyViewerLeftButtonCancelDrag`.
    pub fn topology_viewer_left_button_cancel_drag(&self) {
        self.with_controller((), |c| c.left_button_cancel_drag(Pane::Topology));
    }

    /// `TopologyViewerRightButtonCancelDrag`.
    pub fn topology_viewer_right_button_cancel_drag(&self) {
        self.with_controller((), |c| c.right_button_cancel_drag(Pane::Topology));
    }
}

/// The rectangle around a path, widened by 5 mm so the route is not at the edge of the map viewer.
fn bounds_of(path: &[PointF]) -> Option<RectangleF> {
    let first = path.first()?;
    let (mut left, mut right, mut top, mut bottom) = (first.x, first.x, first.y, first.y);
    for p in path {
        left = left.min(p.x);
        right = right.max(p.x);
        top = top.min(p.y);
        bottom = bottom.max(p.y);
    }
    const MARGIN: f32 = 5.0;
    Some(RectangleF::new(left - MARGIN, top - MARGIN, right - left + 2.0 * MARGIN, bottom - top + 2.0 * MARGIN))
}
