//! `CoursePartBannerViewModel.cs` (phase 5, batch 5.2c-1): the banner above the map that chooses the part of a
//! multi-part course and the variation of a course with forks or loops.
//!
//! The C# view model keeps a reference to the controller and reacts to changes of its observable properties
//! (`OnSelectedPartIndexChanged`, `OnCurrentVariationChanged`, `OnNumberOfPartsChanged`). Here the properties
//! are fields read by the interface, the changes go through setters that run the same reactions only when the
//! value changes (as `[ObservableProperty]` does), and the controller is passed to each call (decision D13: no
//! shared mutable references).

use crate::dialogs::CoursePartPropertiesDialogViewModel;
use crate::ui_text;
use crate::user_interface::show_dialog;
use pp_core::controller::{Controller, ControllerResult, VariationDescriber};
use pp_core::services::DialogService;
use std::sync::Arc;

/// The course part banner (`CoursePartBannerViewModel`).
#[derive(Debug, Clone, PartialEq)]
pub struct CoursePartBannerViewModel {
    /// The banner is shown (`BannerVisible`).
    pub banner_visible: bool,
    /// The variation list is enabled (`EnableVariations`).
    pub enable_variations: bool,
    /// The part list is enabled (`EnableParts`).
    pub enable_parts: bool,
    /// The part properties button is enabled (`EnableProperties`).
    pub enable_properties: bool,
    /// The variations to choose from (`AvailableVariations`).
    pub available_variations: Vec<VariationDescriber>,
    /// The variation shown (`CurrentVariation`).
    pub current_variation: Option<VariationDescriber>,
    /// "All parts", then "Part 1 (of n)" and so on (`AvailableParts`).
    pub available_parts: Vec<String>,
    /// The index in `available_parts` (`SelectedPartIndex`).
    pub selected_part_index: i32,
    /// The number of parts (`NumberOfParts`).
    pub number_of_parts: i32,
}

impl Default for CoursePartBannerViewModel {
    fn default() -> Self {
        CoursePartBannerViewModel {
            banner_visible: false,
            enable_variations: false,
            enable_parts: false,
            enable_properties: false,
            available_variations: Vec::new(),
            current_variation: None,
            available_parts: vec![ui_text::ALL_PARTS().to_string()],
            selected_part_index: 0,
            number_of_parts: 1,
        }
    }
}

impl CoursePartBannerViewModel {
    /// A banner with only "All parts" (the constructor).
    pub fn new() -> CoursePartBannerViewModel {
        CoursePartBannerViewModel::default()
    }

    /// The selected part: -1 for all parts, otherwise from 0 (`SelectedPart`).
    pub fn selected_part(&self) -> i32 {
        if self.selected_part_index < 0 { -1 } else { self.selected_part_index - 1 }
    }

    /// Selects a part: -1 for all parts (`SelectedPart` setter).
    pub fn set_selected_part(&mut self, controller: &mut Controller, value: i32) -> ControllerResult<()> {
        self.set_selected_part_index(controller, value + 1)
    }

    /// Changes the index of the part list and selects that part in the controller (`OnSelectedPartIndexChanged`).
    pub fn set_selected_part_index(&mut self, controller: &mut Controller, value: i32) -> ControllerResult<()> {
        if self.selected_part_index == value {
            return Ok(());
        }
        self.selected_part_index = value;
        controller.select_part(self.selected_part())?;
        self.enable_properties = controller.number_of_parts()? > 1 && controller.current_part()? >= 0;
        Ok(())
    }

    /// Changes the number of parts, rebuilds the part list and selects all parts (`OnNumberOfPartsChanged`).
    pub fn set_number_of_parts(&mut self, controller: &mut Controller, value: i32) -> ControllerResult<()> {
        if self.number_of_parts == value {
            return Ok(());
        }
        self.number_of_parts = value;
        let mut parts = vec![ui_text::ALL_PARTS().to_string()];
        for i in 1..=self.number_of_parts {
            parts.push(
                ui_text::PART_X_OF_Y().replace("{0}", &i.to_string()).replace("{1}", &self.number_of_parts.to_string()),
            );
        }
        self.available_parts = parts;
        self.set_selected_part(controller, -1)
    }

    /// Chooses the variation shown (`OnCurrentVariationChanged`).
    pub fn set_current_variation(
        &mut self,
        controller: &mut Controller,
        value: Option<VariationDescriber>,
    ) -> ControllerResult<()> {
        if self.current_variation == value {
            return Ok(());
        }
        self.current_variation = value;
        if let Some(variation) = &self.current_variation {
            controller.set_current_variation(variation)?;
        }
        Ok(())
    }

    /// The part properties button (`PropertiesButtonClicked`): the dialog of the part options of the current
    /// part. The lock of the controller is not needed while the dialog is shown, so the caller passes the
    /// controller only for the reads and the change.
    pub fn properties_button_clicked(
        &mut self,
        controller: &mut Controller,
        dialogs: Option<&Arc<dyn DialogService>>,
    ) -> ControllerResult<()> {
        let current_part = controller.current_part()?;
        let number_of_parts = controller.number_of_parts()?;
        if current_part >= 0 && number_of_parts >= 0 {
            let mut vm = CoursePartPropertiesDialogViewModel {
                part_options: controller.active_part_options()?,
                show_finish_circle_enabled: current_part != number_of_parts - 1,
            };
            if show_dialog(dialogs, &mut vm)
                && let Some(part_options) = vm.part_options
            {
                controller.change_active_part_options(part_options)?;
            }
        }
        Ok(())
    }

    /// Updates the banner from the controller (`UpdatePartBanner`).
    pub fn update_part_banner(&mut self, controller: &mut Controller) -> ControllerResult<()> {
        if controller.number_of_parts()? <= 1 && !controller.has_variations()? {
            self.banner_visible = false;
        } else {
            if controller.has_variations()? {
                self.available_variations = controller.get_variations()?;
                let current = controller.current_variation()?;
                self.set_current_variation(controller, Some(current))?;
                self.enable_variations = true;
            } else {
                self.available_variations.clear();
                self.enable_variations = false;
            }

            if controller.number_of_parts()? >= 2 {
                let number_of_parts = controller.number_of_parts()?;
                self.set_number_of_parts(controller, number_of_parts)?;
                let current_part = controller.current_part()?;
                self.set_selected_part(controller, current_part)?;
                self.enable_parts = true;
                self.enable_properties = controller.current_part()? >= 0;
            } else {
                self.enable_parts = false;
                self.enable_properties = false;
            }

            self.banner_visible = true;
        }
        Ok(())
    }
}
