//! `DescriptionPopupViewModel.cs` (phase 5, batch 5.2c-1): the popup of the description viewer that chooses a
//! symbol or enters a text for one box of the control descriptions.
//!
//! The popup is a grid of 8 columns: symbol buttons (a wide symbol takes a whole row), an optional "no symbol"
//! button, a separator and a text box. The images of the symbols are drawn once at the size of a box and kept
//! in a [`SymbolImageCache`]; in C# the cache is a static instance, here the description viewer owns it and
//! passes it to the popup.

use crate::description_viewer::DescriptionChangeData;
use crate::ui_text;
use pp_core::symbol_db::{Symbol, SymbolDB};
use pp_graphics::cmyk_color::{CmykColor, DefaultColorConverter};
use pp_graphics::color::Color;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_target::GraphicsError;
use pp_graphics::graphics_target::{BitmapGraphicsTargetProvider, GraphicsBitmap, GraphicsKey};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use std::collections::HashMap;
use std::sync::Arc;

/// The id of the "no symbol" image (`NoSymbolId`).
pub const NO_SYMBOL_ID: &str = "none";

/// What a popup shows (`PopupConfigurationData`).
#[derive(Debug, Clone, PartialEq)]
pub struct PopupConfigurationData {
    /// The number of columns (`Columns`; the popup always uses 8).
    pub columns: i32,
    /// The kind of the symbols shown first, or `'\0'` (`KindFirst`).
    pub kind_first: char,
    /// The kind of the symbols shown after a separator, or `'\0'` (`KindSecond`).
    pub kind_second: char,
    /// A "no symbol" button (`NoSymbol`).
    pub no_symbol: bool,
    /// The help text of the text box; no text box when `None` (`TextBoxInfo`).
    pub text_box_info: Option<String>,
    /// The initial text of the text box (`InitialText`).
    pub initial_text: Option<String>,
    /// The width of the text box in columns (`TextBoxWidth`).
    pub text_box_width: i32,
}

/// What a cell of the grid holds (the subclasses of `PopupGridItemViewModel`).
#[derive(Clone)]
pub enum PopupGridItemKind {
    /// A symbol button; `symbol` is `None` for the "no symbol" button (`ButtonGridItemViewModel`).
    Button {
        /// The image of the button (`ButtonBitmap`).
        button_bitmap: Arc<dyn GraphicsBitmap>,
        /// The symbol (`Symbol`).
        symbol: Option<Arc<Symbol>>,
    },
    /// A separator (`SeparatorGridItemViewModel`).
    Separator,
    /// A text box (`TextBoxGridItemViewModel`).
    TextBox {
        /// The text typed (`InputText`).
        input_text: String,
        /// The text shown when it is empty (`PlaceholderText`).
        placeholder_text: String,
    },
}

/// A cell of the grid (`PopupGridItemViewModel`).
#[derive(Clone)]
pub struct PopupGridItem {
    /// `Row`.
    pub row: i32,
    /// `Column`.
    pub column: i32,
    /// `ColumnSpan`.
    pub column_span: i32,
    /// The help text shown for the cell (`InfoText`).
    pub info_text: String,
    /// The content.
    pub kind: PopupGridItemKind,
}

/// The images of the symbols at one size (`SymbolImageCache`).
pub struct SymbolImageCache {
    provider: Arc<dyn BitmapGraphicsTargetProvider>,
    symbol_db: Option<Arc<SymbolDB>>,
    standard: String,
    box_size: i32,
    cache: HashMap<String, Arc<dyn GraphicsBitmap>>,
}

impl SymbolImageCache {
    /// An empty cache that draws with a bitmap target provider (`Services.BitmapGraphicsTargetProvider`).
    pub fn new(provider: Arc<dyn BitmapGraphicsTargetProvider>) -> SymbolImageCache {
        SymbolImageCache { provider, symbol_db: None, standard: String::new(), box_size: 0, cache: HashMap::new() }
    }

    /// Sets the symbols and the box size; changing them clears the cache (`Configure`).
    pub fn configure(&mut self, symbol_db: &Arc<SymbolDB>, box_size: i32) {
        let same_db = self.symbol_db.as_ref().is_some_and(|db| Arc::ptr_eq(db, symbol_db));
        if !same_db || self.box_size != box_size {
            self.symbol_db = Some(Arc::clone(symbol_db));
            self.box_size = box_size;
            self.standard = symbol_db.standard().to_string();
            self.cache.clear();
        }
    }

    /// The image of a symbol, or of "no symbol" for [`NO_SYMBOL_ID`] (`GetSymbolImage`).
    pub fn get_symbol_image(&mut self, symbol_id: &str) -> Result<Arc<dyn GraphicsBitmap>, GraphicsError> {
        let Some(symbol_db) = self.symbol_db.clone() else {
            return Err(GraphicsError::InvalidOperation("SymbolImageCache not configured with SymbolDB".to_string()));
        };
        if symbol_db.standard() != self.standard {
            self.cache.clear();
            self.standard = symbol_db.standard().to_string();
        }
        if let Some(image) = self.cache.get(symbol_id) {
            return Ok(Arc::clone(image));
        }

        let transparent = CmykColor::from_cmyka(0.0, 0.0, 0.0, 0.0, 0.0);
        let image: Arc<dyn GraphicsBitmap> = if symbol_id == NO_SYMBOL_ID {
            // A dark red square inside the box.
            let (width, height) = (self.box_size, self.box_size);
            let mut target = self.provider.create_bitmap_graphics_target(
                width,
                height,
                transparent,
                Arc::new(DefaultColorConverter),
            )?;
            target.push_anti_aliasing(false)?;
            let mut rect = RectangleF::new(0.0, 0.0, width as f32, height as f32);
            rect.inflate(-1.5, -1.5);
            let pen = GraphicsKey::new();
            target.create_pen(
                pen,
                CmykColor::from_color(Color::from_rgb(139, 0, 0)),
                1.0,
                LineCapMode::Flat,
                LineJoinMode::Miter,
                5.0,
            )?;
            target.draw_rectangle(pen, rect)?;
            Arc::from(target.finish_bitmap()?)
        } else {
            let symbol = symbol_db.symbol(symbol_id).map_err(|e| GraphicsError::Argument(e.to_string()))?;
            let width = if symbol.is_wide() { self.box_size * 8 } else { self.box_size };
            let height = self.box_size;
            let mut target = self.provider.create_bitmap_graphics_target(
                width,
                height,
                transparent,
                Arc::new(DefaultColorConverter),
            )?;
            target.push_anti_aliasing(true)?;
            symbol.draw(
                target.as_mut(),
                CmykColor::from_color(Color::from_rgb(0, 0, 0)),
                RectangleF::new(0.0, 0.0, width as f32, height as f32),
            )?;
            Arc::from(target.finish_bitmap()?)
        };
        self.cache.insert(symbol_id.to_string(), Arc::clone(&image));
        Ok(image)
    }
}

/// The popup (`DescriptionPopupViewModel`).
#[derive(Clone)]
pub struct DescriptionPopupViewModel {
    /// `Rows`.
    pub rows: i32,
    /// `Columns`.
    pub columns: i32,
    /// What the choice changes (`DescriptionChangeData`).
    pub description_change_data: DescriptionChangeData,
    /// The cells (`MenuItems`).
    pub menu_items: Vec<PopupGridItem>,
    symbol_db: Arc<SymbolDB>,
    lang_id: String,
    custom_symbol_text: HashMap<String, String>,
    current_row: i32,
    current_col: i32,
}

impl DescriptionPopupViewModel {
    /// Builds the popup: configures the image cache at the size of a cell and adds the cells (the constructor).
    pub fn new(
        symbol_db: &Arc<SymbolDB>,
        lang_id: &str,
        custom_symbol_text: &HashMap<String, String>,
        cell_content_pixel_size: i32,
        description_change_data: DescriptionChangeData,
        popup_configuration_data: &PopupConfigurationData,
        image_cache: &mut SymbolImageCache,
    ) -> Result<DescriptionPopupViewModel, GraphicsError> {
        let mut vm = DescriptionPopupViewModel {
            rows: 0,
            columns: 8,
            description_change_data,
            menu_items: Vec::new(),
            symbol_db: Arc::clone(symbol_db),
            lang_id: lang_id.to_string(),
            custom_symbol_text: custom_symbol_text.clone(),
            current_row: 0,
            current_col: 0,
        };
        // Cache symbol images at the exact size that will be drawn, for best look.
        image_cache.configure(symbol_db, cell_content_pixel_size);
        vm.add_items(popup_configuration_data, image_cache)?;
        vm.rows = vm.current_row + if vm.current_col > 0 { 1 } else { 0 };
        Ok(vm)
    }

    /// Adds the cells of a configuration (`AddItems`).
    pub fn add_items(
        &mut self,
        popup_data: &PopupConfigurationData,
        cache: &mut SymbolImageCache,
    ) -> Result<(), GraphicsError> {
        if popup_data.kind_first != '\0' {
            self.add_symbols_of_kind(popup_data.kind_first, cache)?;
        }
        if popup_data.no_symbol {
            self.add_no_symbol(cache)?;
        }
        if popup_data.kind_second != '\0' {
            self.add_separator();
            self.add_symbols_of_kind(popup_data.kind_second, cache)?;
        }
        if let Some(info) = &popup_data.text_box_info {
            let initial = popup_data.initial_text.clone().unwrap_or_default();
            self.add_textbox(info, &initial, popup_data.text_box_width);
        }
        Ok(())
    }

    fn add_separator(&mut self) {
        let columns = self.columns;
        self.add_item(" ".to_string(), PopupGridItemKind::Separator, columns);
    }

    fn add_no_symbol(&mut self, cache: &mut SymbolImageCache) -> Result<(), GraphicsError> {
        let image = cache.get_symbol_image(NO_SYMBOL_ID)?;
        self.add_item(
            ui_text::NO_SYMBOL().to_string(),
            PopupGridItemKind::Button { button_bitmap: image, symbol: None },
            1,
        );
        Ok(())
    }

    fn add_symbols_of_kind(&mut self, kind: char, cache: &mut SymbolImageCache) -> Result<(), GraphicsError> {
        for symbol in self.symbol_db.all_symbols() {
            if symbol.kind() == kind && symbol.has_visual_image() {
                let image = cache.get_symbol_image(symbol.id())?;
                let mut text = symbol.get_name(&self.lang_id).unwrap_or_default().to_string();
                if let Some(custom_text) = self.custom_symbol_text.get(symbol.id()) {
                    // Remove the {0} fill-in, and add the custom text after the regular name of the symbol.
                    let custom_text = custom_text.replace("{0}", "");
                    text += &format!(" ({})", custom_text.trim());
                }
                let span = if symbol.is_wide() { 8 } else { 1 };
                self.add_item(text, PopupGridItemKind::Button { button_bitmap: image, symbol: Some(symbol) }, span);
            }
        }
        Ok(())
    }

    fn add_textbox(&mut self, info_text: &str, initial_text: &str, width: i32) {
        // As in C#, the initial text is also the placeholder.
        self.add_item(
            info_text.to_string(),
            PopupGridItemKind::TextBox {
                input_text: initial_text.to_string(),
                placeholder_text: initial_text.to_string(),
            },
            width,
        );
    }

    fn add_item(&mut self, info_text: String, kind: PopupGridItemKind, column_span: i32) {
        if self.current_col + column_span > self.columns {
            self.current_row += 1;
            self.current_col = 0;
        }
        self.menu_items.push(PopupGridItem {
            row: self.current_row,
            column: self.current_col,
            column_span,
            info_text,
            kind,
        });
        self.current_col += column_span;
        if self.current_col >= self.columns {
            self.current_row += 1;
            self.current_col = 0;
        }
    }
}
