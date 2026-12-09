//! `DescriptionViewerViewModel.cs` (phase 5, batch 5.2c-1): the control descriptions of the left column, the
//! selection of a line and the popup that changes a box.

use crate::description_popup::{DescriptionPopupViewModel, PopupConfigurationData, SymbolImageCache};
use crate::ui_text;
use pp_core::controller::{Controller, ControllerResult, DescriptionChangeKind, DescriptionValue};
use pp_core::course_view::CourseViewKind;
use pp_core::description_formatter::{DescriptionBox, DescriptionLine};
use pp_core::description_renderer::{DescriptionRenderer, HitTestKind, HitTestResult};
use pp_core::symbol_db::SymbolDB;
use pp_core::util;
use pp_graphics::graphics_target::GraphicsError;
use std::collections::HashMap;
use std::sync::Arc;

/// The description shown (`DescriptionData`).
#[derive(Debug, Clone, PartialEq)]
pub struct DescriptionData {
    /// The lines (`Description`).
    pub description: Vec<DescriptionLine>,
    /// The kind of course view (`CourseKind`).
    pub course_kind: CourseViewKind,
    /// The column of the score, or -1 (`ScoreColumn`).
    pub score_column: i32,
    /// The view is a part of a course (`IsCoursePart`).
    pub is_course_part: bool,
    /// The course has a length entered by hand (`HasCustomLength`).
    pub has_custom_length: bool,
    /// The language of the descriptions (`LangId`).
    pub lang_id: String,
}

/// The lines selected (`SelectedLines`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedLines {
    /// `FirstLine`.
    pub first_line: i32,
    /// `LastLine`.
    pub last_line: i32,
}

/// What a popup changes (`DescriptionChangeData`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptionChangeData {
    /// `DescriptionChangeKind`.
    pub description_change_kind: DescriptionChangeKind,
    /// `ChangedLine`.
    pub changed_line: i32,
    /// `ChangedBox`.
    pub changed_box: i32,
}

/// A change made in a popup, with its new value (`DescriptionChangeCommandData`).
#[derive(Debug, Clone)]
pub struct DescriptionChangeCommandData {
    /// What is changed.
    pub change: DescriptionChangeData,
    /// The new value (`NewValue`).
    pub new_value: DescriptionValue,
}

/// The description viewer (`DescriptionViewerViewModel`).
#[derive(Default)]
pub struct DescriptionViewerViewModel {
    /// `DescriptionData`.
    pub description_data: Option<DescriptionData>,
    /// `Selection`.
    pub selection: Option<SelectedLines>,
    /// The custom texts of the symbols in the language of the descriptions (`CustomSymbolText`).
    pub custom_symbol_text: HashMap<String, String>,
    symbol_db: Option<Arc<SymbolDB>>,
    image_cache: Option<SymbolImageCache>,
}

/// The text of a box; empty for a symbol or an empty box (the `(string)` casts of C#, which give null).
fn box_text(line: &DescriptionLine, box_index: usize) -> String {
    match line.boxes.get(box_index) {
        Some(Some(DescriptionBox::Text(text))) => text.clone(),
        _ => String::new(),
    }
}

/// The box holds a symbol (`is Symbol`).
fn box_is_symbol(line: &DescriptionLine, box_index: usize) -> bool {
    matches!(line.boxes.get(box_index), Some(Some(DescriptionBox::Symbol(_))))
}

impl DescriptionViewerViewModel {
    /// The symbol database, set once (`SymbolDB` setter), and the cache of the images of the popup, drawn with the
    /// image cache given (the static `SymbolImageCache.Instance` of C#).
    pub fn set_symbol_db(&mut self, symbol_db: &Arc<SymbolDB>, image_cache: SymbolImageCache) {
        debug_assert!(self.symbol_db.is_none(), "Symbol database cannot be set more than once");
        if self.symbol_db.is_none() {
            self.symbol_db = Some(Arc::clone(symbol_db));
            self.image_cache = Some(image_cache);
        }
    }

    /// Follows the symbol database of the controller. In C# `SymbolDB` is one mutable object whose `Standard` changes when
    /// the event is loaded or the standard is changed; here the controller replaces its `Arc` (`set_description_standard`),
    /// so the viewer takes the current one: without it the popups kept the standard of the database made at startup
    /// (2004) and showed 70 symbols of column D instead of the 73 of the standard 2018 of the event.
    pub fn update_symbol_db(&mut self, symbol_db: &Arc<SymbolDB>) {
        if self.symbol_db.as_ref().is_none_or(|db| !Arc::ptr_eq(db, symbol_db)) {
            self.symbol_db = Some(Arc::clone(symbol_db));
        }
    }

    /// The symbol database (`SymbolDB`).
    pub fn symbol_db(&self) -> Option<&Arc<SymbolDB>> {
        self.symbol_db.as_ref()
    }

    /// Selects a line in the controller, or nothing (`SelectLineCommand`).
    pub fn select_line(&self, controller: &mut Controller, lines: Option<SelectedLines>) -> ControllerResult<()> {
        controller.select_description_line(lines.map_or(-1, |l| l.first_line))
    }

    /// Applies the change made in a popup (`DescriptionChangeCommand`).
    pub fn description_change(
        &self,
        controller: &mut Controller,
        data: &DescriptionChangeCommandData,
    ) -> ControllerResult<()> {
        controller.description_change(
            data.change.description_change_kind,
            data.change.changed_line,
            data.change.changed_box,
            &data.new_value,
        )
    }

    /// The popup for a click in the description, or `None` when the box cannot be changed (`GetPopupMenu`).
    pub fn get_popup_menu(
        &mut self,
        hit_test: &HitTestResult,
        renderer: &DescriptionRenderer,
        cell_content_pixel_size: i32,
    ) -> Result<Option<DescriptionPopupViewModel>, GraphicsError> {
        let (Some(symbol_db), Some(data)) = (self.symbol_db.clone(), self.description_data.as_ref()) else {
            return Ok(None);
        };
        let description = renderer.description();
        let first = hit_test.first_line.max(0) as usize;
        let line = &description[first];
        let box_index = hit_test.box_index;

        let mut popup_kind = DescriptionChangeKind::None;
        let mut popup_data: Option<PopupConfigurationData> = None;
        let config = |columns: i32,
                      first: char,
                      second: char,
                      no_symbol: bool,
                      info: Option<&str>,
                      initial: Option<String>,
                      width: i32| {
            PopupConfigurationData {
                columns,
                kind_first: first,
                kind_second: second,
                no_symbol,
                text_box_info: info.map(str::to_string),
                initial_text: initial,
                text_box_width: width,
            }
        };

        match hit_test.kind {
            HitTestKind::NormalBox => {
                if data.score_column >= 0 && box_index == data.score_column {
                    if !box_is_symbol(line, 0) {
                        popup_data = Some(config(
                            8,
                            '\0',
                            '\0',
                            false,
                            Some(ui_text::ENTER_SCORE()),
                            Some(box_text(line, box_index as usize)),
                            2,
                        ));
                        popup_kind = DescriptionChangeKind::Score;
                    }
                } else if box_index == 0 {
                    // Can't change the sequence number.
                } else if box_index == 1 {
                    if !box_is_symbol(line, 0) {
                        popup_data =
                            Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_CODE()), Some(box_text(line, 1)), 2));
                        popup_kind = DescriptionChangeKind::Code;
                    }
                } else if box_index == 4 {
                    popup_data = Some(config(8, 'E', 'D', true, None, None, 0));
                    popup_kind = DescriptionChangeKind::DescriptionBox;
                } else if box_index == 5 {
                    let initial_text = box_text(line, 5);
                    popup_data =
                        Some(config(8, 'F', '\0', true, Some(ui_text::ENTER_DIMENSIONS()), Some(initial_text), 4));
                    popup_kind = DescriptionChangeKind::DescriptionBox;
                } else {
                    let kind = char::from(b'A' + box_index as u8);
                    popup_data = Some(config(8, kind, '\0', true, None, None, 0));
                    popup_kind = DescriptionChangeKind::DescriptionBox;
                }
            }
            HitTestKind::Directive => {
                if let Some(Some(DescriptionBox::Symbol(current))) = line.boxes.first() {
                    let kind = current.kind(); // Allow changing in the existing kind only.
                    if kind == 'X' || kind == 'Y' || kind == 'Z' {
                        popup_data = Some(config(1, kind, '\0', false, None, None, 0));
                        popup_kind = DescriptionChangeKind::Directive;
                    }
                }
            }
            HitTestKind::Title => {
                let text = combine_box_texts(description, hit_test.first_line, hit_test.last_line, 0, "|");
                popup_data = Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_EVENT_TITLE()), Some(text), 8));
                popup_kind = DescriptionChangeKind::Title;
            }
            HitTestKind::SecondaryTitle => {
                let text = combine_box_texts(description, hit_test.first_line, hit_test.last_line, 0, "|");
                popup_data = Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_SECONDARY_TITLE()), Some(text), 8));
                popup_kind = DescriptionChangeKind::SecondaryTitle;
            }
            HitTestKind::Header => {
                if box_index == 0 && data.course_kind != CourseViewKind::AllControls {
                    // Course name. Remove the part number of a course part.
                    let mut course_name = box_text(line, 0);
                    if data.is_course_part && course_name.chars().count() > 2 {
                        let cut = course_name.rfind('-').unwrap_or(0);
                        course_name.truncate(cut);
                    }
                    popup_data =
                        Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_COURSE_NAME()), Some(course_name), 6));
                    popup_kind = DescriptionChangeKind::CourseName;
                } else if box_index == 1 && data.course_kind == CourseViewKind::Normal {
                    // Course length; empty when it is calculated automatically.
                    let length_text = if data.has_custom_length {
                        util::remove_suffix(Some(&box_text(line, 1)), "km").unwrap_or_default()
                    } else {
                        String::new()
                    };
                    popup_data =
                        Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_LENGTH()), Some(length_text), 4));
                    popup_kind = DescriptionChangeKind::Length;
                } else if box_index == 2 {
                    let climb_text = util::remove_meter_suffix(Some(&box_text(line, 2))).unwrap_or_default();
                    popup_data = Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_CLIMB()), Some(climb_text), 4));
                    popup_kind = DescriptionChangeKind::Climb;
                }
            }
            HitTestKind::Key => {
                popup_data =
                    Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_SYMBOL_TEXT()), Some(box_text(line, 1)), 8));
                popup_kind = DescriptionChangeKind::Key;
            }
            HitTestKind::OtherTextLine => {
                let text = combine_box_texts(description, hit_test.first_line, hit_test.last_line, 0, "|");
                popup_data = Some(config(8, '\0', '\0', false, Some(ui_text::ENTER_TEXT_LINE()), Some(text), 8));
                popup_kind = DescriptionChangeKind::TextLine;
            }
            _ => debug_assert!(false, "bad hit test kind"),
        }

        let Some(popup_data) = popup_data else {
            return Ok(None);
        };
        if popup_kind == DescriptionChangeKind::None {
            return Ok(None);
        }
        let lang_id = data.lang_id.clone();
        let change = DescriptionChangeData {
            description_change_kind: popup_kind,
            changed_line: hit_test.first_line,
            changed_box: hit_test.box_index,
        };
        let Some(cache) = self.image_cache.as_mut() else {
            return Ok(None);
        };
        DescriptionPopupViewModel::new(
            &symbol_db,
            &lang_id,
            &self.custom_symbol_text,
            cell_content_pixel_size,
            change,
            &popup_data,
            cache,
        )
        .map(Some)
    }
}

/// The texts of one box of several lines, joined (`CombineBoxTexts`).
fn combine_box_texts(
    description: &[DescriptionLine],
    first_line: i32,
    last_line: i32,
    box_number: usize,
    combine_with: &str,
) -> String {
    let mut result = String::new();
    for l in first_line..=last_line {
        if !result.is_empty() {
            result += combine_with;
        }
        if let Some(line) = description.get(l.max(0) as usize) {
            result += &box_text(line, box_number);
        }
    }
    result
}
