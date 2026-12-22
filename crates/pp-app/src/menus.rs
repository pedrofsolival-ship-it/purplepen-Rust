//! The main menu, the toolbar and the key bindings of the main window (batch 5.5a).
//!
//! The tables are generated from `MainWindow.axaml` ([`crate::menus_gerados`], by `rust/tools/menus-egui/gerar.ps1`):
//! each item names its C# command (`AddBendCommand`) and parameter, and its `IsChecked`, `IsVisible` and
//! `IsEnabled` bindings by their C# names. This module evaluates those names on the [`Instantaneo`] of the main
//! window ([`ligacao`]), draws the menus and the toolbar from the tables, and turns a click or a key into an
//! [`Acao`], which the application runs on the worker with `MainWindowViewModel::execute_command` (the command, its
//! `CanExecute` and its visibility come from `pp_app_core::main_window_commands::COMMANDS`).

use crate::nucleo::Instantaneo;
use crate::teclas_menu::Teclas;
use egui::{
    Color32, Context, Event, Image, InputState, Key, KeyboardShortcut, Modifiers, TextureHandle, TextureOptions, Ui,
    Vec2, ViewportCommand,
};
use pp_app_core::main_window_commands::remove_access_key_marker;
use pp_skia::skia_safe as sk;
use std::collections::HashMap;

pub use crate::menus_gerados::{BARRA, MENU_PRINCIPAL, TECLAS};

/// The text of an item: a text of `UIText.resx` (English text, key), a binding of the view model, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Titulo {
    /// (English text with its access key marker, `UIText` key).
    Texto(&'static str, &'static str),
    /// A text property of the view model (`UndoCommandName`).
    Ligacao(&'static str),
    /// No text.
    Nenhum,
}

/// A menu item with a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    /// `Header`.
    pub titulo: Titulo,
    /// The C# command (`Command`), for example `"SaveCommand"`.
    pub comando: &'static str,
    /// `CommandParameter`.
    pub parametro: Option<&'static str>,
    /// `Gesture` (the Windows and Linux one).
    pub atalho: Option<&'static str>,
    /// The icon: `"vector:open"`, `"vector:undo:CanUndo"` (the binding of its enabled look) or `"png:addStart.png"`.
    pub icone: Option<&'static str>,
    /// `IsChecked` binding.
    pub marcada: Option<&'static str>,
    /// `ToggleType`.
    pub alternancia: Option<&'static str>,
    /// `IsVisible` binding (`!` negates).
    pub visivel: Option<&'static str>,
    /// `IsEnabled` binding.
    pub ativa: Option<&'static str>,
}

/// An entry of a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entrada {
    /// An item with a command.
    Item(Item),
    /// A separator, with its `IsVisible` binding.
    Separador {
        /// `IsVisible`.
        visivel: Option<&'static str>,
    },
    /// A submenu.
    Sub {
        /// `Header`.
        titulo: Titulo,
        /// `IsVisible`.
        visivel: Option<&'static str>,
        /// `IsEnabled`.
        ativa: Option<&'static str>,
        /// The icon.
        icone: Option<&'static str>,
        /// The entries.
        filhos: &'static [Entrada],
    },
}

/// An element of the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ferramenta {
    /// A button with a command.
    Botao {
        /// `x:Name`.
        nome: &'static str,
        /// `Command`.
        comando: &'static str,
        /// `ToolTip.Tip`.
        dica: Titulo,
        /// The text beside the icon.
        texto: Titulo,
        /// The icon.
        icone: Option<&'static str>,
    },
    /// A separator.
    Separador,
    /// A drop-down menu.
    Menu {
        /// `x:Name`.
        nome: &'static str,
        /// The text.
        texto: Titulo,
        /// The icon.
        icone: Option<&'static str>,
        /// `IsEnabled`.
        ativa: Option<&'static str>,
        /// The items.
        filhos: &'static [Entrada],
    },
}

/// What the user asked for in the menus, toolbar, keys or panels; run by the application.
#[derive(Debug, Clone, PartialEq)]
pub enum Acao {
    /// A command of the main window, with its parameter.
    Comando(&'static str, Option<&'static str>),
}

/// The value of a boolean binding of the main window (a property of `MainWindowViewModel_Commands`), `!` negating;
/// `None` for an unknown name. `ShowHiddenHelpMenus` comes from the keyboard ([`ContextoMenus::ocultos`]).
pub fn ligacao(nome: &str, i: &Instantaneo, ocultos: bool) -> Option<bool> {
    if let Some(n) = nome.strip_prefix('!') {
        return ligacao(n, i, ocultos).map(|b| !b);
    }
    let m = &i.menu;
    Some(match nome {
        "IsNotMacOS" => cfg!(not(target_os = "macos")),
        "CanCancelMode" => m.can_cancel_mode,
        "CanClearSelection" => m.can_clear_selection,
        "CanUndo" => m.can_undo,
        "CanRedo" => m.can_redo,
        "CanAddBend" => m.can_add_bend,
        "CanAddGap" => m.can_add_gap,
        "CanAddMapExchangeAny" => m.can_add_map_exchange_any,
        "CanSetLegFlagging" => m.can_set_leg_flagging,
        "IsVisibleSetPrintAreaThisPart" => m.is_visible_set_print_area_this_part,
        "IsVisibleClearOtherCourses" => m.is_visible_clear_other_courses,
        "IsVisibleDangerousArea" => m.is_visible_dangerous_area,
        "IsVisibleTranslatedWebSite" => m.is_visible_translated_web_site,
        "AddOutOfBoundsUsesDangerousIcon" => m.add_out_of_bounds_uses_dangerous_icon,
        "ShowHiddenHelpMenus" => ocultos,
        "Zoom50Checked" => m.zoom_checked[0],
        "Zoom100Checked" => m.zoom_checked[1],
        "Zoom150Checked" => m.zoom_checked[2],
        "Zoom200Checked" => m.zoom_checked[3],
        "Zoom300Checked" => m.zoom_checked[4],
        "Zoom500Checked" => m.zoom_checked[5],
        "Zoom1000Checked" => m.zoom_checked[6],
        "IntensityVeryLowChecked" => m.intensity_checked[0],
        "IntensityLowChecked" => m.intensity_checked[1],
        "IntensityMediumChecked" => m.intensity_checked[2],
        "IntensityHighChecked" => m.intensity_checked[3],
        "IntensityFullChecked" => m.intensity_checked[4],
        "ThemeLightChecked" => m.theme_light_checked,
        "ThemeDarkChecked" => m.theme_dark_checked,
        "ThemeSystemChecked" => m.theme_system_checked,
        "QualityUltraChecked" => m.quality_ultra_checked,
        "QualityHighChecked" => m.quality_high_checked,
        "QualityMediumChecked" => m.quality_medium_checked,
        "QualityLowChecked" => m.quality_low_checked,
        "QualityMinimumChecked" => m.quality_minimum_checked,
        "ShowPrintArea" => m.show_print_area,
        "ShowToolTips" => m.show_tool_tips,
        "ViewAllControlsChecked" => m.view_all_controls_checked,
        "SendStatisticsChecked" => m.send_statistics_checked,
        "DescriptionStd2004Checked" => m.description_std_2004_checked,
        "DescriptionStd2018Checked" => m.description_std_2018_checked,
        "MapStd2000Checked" => m.map_std_2000_checked,
        "MapStd2017Checked" => m.map_std_2017_checked,
        "MapStdSpr2019Checked" => m.map_std_spr_2019_checked,
        "NoFlaggingChecked" => m.no_flagging_checked,
        "EntireFlaggingChecked" => m.entire_flagging_checked,
        "BeginFlaggingChecked" => m.begin_flagging_checked,
        "EndFlaggingChecked" => m.end_flagging_checked,
        "ShowRouteChoicesChecked" => m.show_route_choices_checked,
        "RouteShowAllChecked" => m.route_show_mode == 0,
        "RouteShowSelectedChecked" => m.route_show_mode == 1,
        "SelectRouteChoiceChecked" => m.select_route_choice_checked,
        "AddRouteChoiceChecked" => m.add_route_choice_checked,
        "BestRouteChoiceChecked" => m.best_route_choice_checked,
        "RouteChoiceLengthChecked" => m.route_choice_length_checked,
        _ => return None,
    })
}

/// The text of a title, without the access key markers.
pub fn texto(titulo: Titulo, i: &Instantaneo) -> String {
    remove_access_key_marker(Some(texto_marcado(titulo, i)))
}

/// The text of a title, with the marker of its access key.
fn texto_marcado(titulo: Titulo, i: &Instantaneo) -> &str {
    match titulo {
        // The text of the key in the current language (batch 6.1); the English literal when the key is missing.
        Titulo::Texto(t, chave) => pp_core::textos::ui(chave, t),
        Titulo::Ligacao(n) => i.textos.get(n).map_or("", String::as_str),
        Titulo::Nenhum => "",
    }
}

/// The toolbar and menu bitmaps of C# (`Assets/Toolbar`), embedded.
macro_rules! pngs {
    ($($n:literal),* $(,)?) => {
        const PNGS: &[(&str, &[u8])] = &[
            $(($n, include_bytes!(concat!("../../../assets/Toolbar/", $n)))),*
        ];
    };
}

pngs!(
    "addBend.png",
    "addControl.png",
    "addFinish.png",
    "addGap.png",
    "addStart.png",
    "addVariation.png",
    "boundaryItem.png",
    "constructionItem.png",
    "dangerousItem.png",
    "descriptionsItem.png",
    "ellipseItem.png",
    "firstAidLocationItem.png",
    "forbiddenRouteMarkingItem.png",
    "imageItem.png",
    "lineItem.png",
    "mandatoryCrossingPointItem.png",
    "mapExchange.png",
    "mapExchangeControlItem.png",
    "mapExchangeSeparateItem.png",
    "mapFlipMenuItem.png",
    "mapIssuePointItem.png",
    "noIcon.png",
    "optionalCrossingPointItem.png",
    "outOfBoundsItem.png",
    "rectangleItem.png",
    "routeChoiceDraw.png",
    "routeChoiceSelect.png",
    "routeChoiceShow.png",
    "registrationMarkItem.png",
    "specialItem.png",
    "textItem.png",
    "textLineItem.png",
    "waterLocationItem.png",
    "whiteOutItem.png",
);

/// Decodes a PNG with Skia into straight RGBA.
pub fn descodificar_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let imagem = sk::Image::from_encoded(sk::Data::new_copy(bytes))?;
    let (w, h) = (imagem.width(), imagem.height());
    let info = sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let linha = info.min_row_bytes();
    let mut rgba = vec![0u8; linha * h as usize];
    if !imagem.read_pixels(&info, &mut rgba, linha, (0, 0), sk::image::CachingHint::Allow) {
        return None;
    }
    Some(egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba))
}

/// The textures of the bitmaps, loaded on first use.
#[derive(Default)]
pub struct Icones {
    texturas: HashMap<&'static str, Option<TextureHandle>>,
}

impl Icones {
    fn png(&mut self, ctx: &Context, nome: &str) -> Option<TextureHandle> {
        let (chave, bytes) = PNGS.iter().find(|(n, _)| *n == nome)?;
        self.texturas
            .entry(chave)
            .or_insert_with(|| {
                descodificar_png(bytes).map(|img| ctx.load_texture(format!("pp-{chave}"), img, TextureOptions::LINEAR))
            })
            .clone()
    }

    /// The image of an icon of the tables, 16 points; `ativo` false greys it.
    pub fn imagem(&mut self, ui: &Ui, icone: &str, ativo: bool, i: &Instantaneo) -> Option<Image<'static>> {
        let lado = Vec2::splat(16.0);
        if let Some(png) = icone.strip_prefix("png:") {
            let tex = self.png(ui.ctx(), png)?;
            let img = Image::new((tex.id(), lado));
            return Some(if ativo { img } else { img.tint(Color32::from_white_alpha(90)) });
        }
        let mut partes = icone.strip_prefix("vector:")?.split(':');
        let nome = partes.next()?;
        let ativo = ativo && partes.next().is_none_or(|b| ligacao(b, i, false).unwrap_or(true));
        let icone = match nome {
            "open" => pp_ui::icones::Icone::Abrir,
            "save" => pp_ui::icones::Icone::Guardar,
            "undo" => pp_ui::icones::Icone::Anular,
            "redo" => pp_ui::icones::Icone::Refazer,
            "delete" => pp_ui::icones::Icone::Eliminar,
            _ => return None,
        };
        let px = (16.0 * ui.ctx().pixels_per_point()).round().max(1.0) as usize;
        let tex = pp_ui::icones::textura(ui.ctx(), icone, ui.visuals().dark_mode, ativo, px);
        Some(Image::new((tex.id(), lado)))
    }
}

/// What the menus need to draw themselves.
pub struct ContextoMenus<'a> {
    /// The main window.
    pub inst: &'a Instantaneo,
    /// The bitmaps.
    pub icones: &'a mut Icones,
    /// Ctrl+Shift or Ctrl+Alt is held (`ShowHiddenHelpMenus`, `TrackModifiers`).
    pub ocultos: bool,
    /// The actions chosen.
    pub acoes: &'a mut Vec<Acao>,
}

impl ContextoMenus<'_> {
    fn verdadeiro(&self, ligacao_opcional: Option<&str>) -> bool {
        ligacao_opcional.is_none_or(|n| ligacao(n, self.inst, self.ocultos).unwrap_or(true))
    }

    fn item_ativo(&self, item: &Item) -> bool {
        self.inst.pode(item.comando) && self.verdadeiro(item.ativa)
    }
}

/// The space kept free below a menu that scrolls, logical pixels.
const MARGEM_MENU: f32 = 8.0;
/// The smallest height of a menu that scrolls, logical pixels.
const ALTURA_MINIMA_MENU: f32 = 120.0;

/// Draws the entries of a menu. A menu taller than the space between its top and the bottom of the window scrolls,
/// so that no entry is out of reach in a small window (the "Add" menu has 25 entries).
pub fn desenhar_entradas(ui: &mut Ui, entradas: &[Entrada], cx: &mut ContextoMenus<'_>) {
    let altura = (ui.ctx().content_rect().bottom() - ui.cursor().top() - MARGEM_MENU).max(ALTURA_MINIMA_MENU);
    egui::ScrollArea::vertical().max_height(altura).auto_shrink([true, true]).show(ui, |ui| {
        // An entry keeps its text on one line: the menu is as wide as its widest entry.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        desenhar_entradas_sem_rolagem(ui, entradas, cx);
    });
}

/// Draws the entries of a menu, one under the other.
fn desenhar_entradas_sem_rolagem(ui: &mut Ui, entradas: &[Entrada], cx: &mut ContextoMenus<'_>) {
    let menu = ui.scope_id();
    let teclas = Teclas::do_menu(ui, &titulos_das_teclas(entradas, cx));
    for (n, entrada) in entradas.iter().enumerate() {
        match entrada {
            Entrada::Separador { visivel } => {
                if cx.verdadeiro(*visivel) {
                    ui.separator();
                }
            }
            Entrada::Sub { titulo, visivel, ativa, filhos, .. } => {
                if !cx.verdadeiro(*visivel) {
                    continue;
                }
                let ativa = cx.verdadeiro(*ativa);
                let rotulo = teclas.rotulo(ui, texto_marcado(*titulo, cx.inst));
                ui.add_enabled_ui(ativa, |ui| {
                    teclas.escolher(ui, menu, n, |ui| {
                        ui.menu_button(rotulo, |ui| desenhar_entradas(ui, filhos, cx));
                    });
                });
            }
            Entrada::Item(item) => {
                if !cx.verdadeiro(item.visivel) || !cx.inst.visivel(item.comando) {
                    continue;
                }
                let ativa = cx.item_ativo(item);
                let marcada = item.marcada.is_some_and(|m| ligacao(m, cx.inst, cx.ocultos).unwrap_or(false));
                let rotulo = teclas.rotulo(ui, texto_marcado(item.titulo, cx.inst));
                let mut botao = if marcada {
                    egui::Button::new(("\u{2714}", rotulo))
                } else if let Some(img) = item.icone.and_then(|i| cx.icones.imagem(ui, i, ativa, cx.inst)) {
                    egui::Button::image_and_text(img, rotulo)
                } else {
                    egui::Button::new(("    ", rotulo))
                };
                if let Some(atalho) = item.atalho {
                    botao = botao.shortcut_text(atalho);
                }
                let (r, pela_tecla) = teclas.escolher(ui, menu, n, |ui| ui.add_enabled(ativa, botao));
                if r.clicked() {
                    cx.acoes.push(Acao::Comando(item.comando, item.parametro));
                }
                if pela_tecla {
                    // A click closes the menus by itself, a key does not.
                    egui::Popup::close_all(ui.ctx());
                    r.surrender_focus();
                }
            }
        }
    }
}

/// The captions of the entries that an access key can choose: drawn and enabled; `None` for the others.
fn titulos_das_teclas(entradas: &[Entrada], cx: &ContextoMenus<'_>) -> Vec<Option<String>> {
    entradas
        .iter()
        .map(|entrada| {
            let (titulo, pode) = match entrada {
                Entrada::Separador { .. } => return None,
                Entrada::Sub { titulo, visivel, ativa, .. } => {
                    (*titulo, cx.verdadeiro(*visivel) && cx.verdadeiro(*ativa))
                }
                Entrada::Item(item) => (
                    item.titulo,
                    cx.verdadeiro(item.visivel) && cx.inst.visivel(item.comando) && cx.item_ativo(item),
                ),
            };
            pode.then(|| texto_marcado(titulo, cx.inst).to_string())
        })
        .collect()
}

/// Draws the main menu bar.
pub fn desenhar_menu(ui: &mut Ui, cx: &mut ContextoMenus<'_>) {
    egui::MenuBar::new().ui(ui, |ui| {
        let barra = ui.scope_id();
        let teclas = Teclas::da_barra(ui.ctx(), &titulos_das_teclas(MENU_PRINCIPAL, cx), cx.inst.livre);
        for (n, entrada) in MENU_PRINCIPAL.iter().enumerate() {
            if let Entrada::Sub { titulo, visivel, filhos, .. } = entrada {
                if !cx.verdadeiro(*visivel) {
                    continue;
                }
                let rotulo = teclas.rotulo(ui, texto_marcado(*titulo, cx.inst));
                ui.add_enabled_ui(cx.inst.livre, |ui| {
                    teclas.escolher(ui, barra, n, |ui| {
                        ui.menu_button(rotulo, |ui| desenhar_entradas(ui, filhos, cx));
                    });
                });
            }
        }
    });
}

/// Draws the toolbar. In a narrow window the buttons go on to a second line instead of being cut off.
pub fn desenhar_barra(ui: &mut Ui, cx: &mut ContextoMenus<'_>) {
    ui.horizontal_wrapped(|ui| {
        // A button keeps its text on one line: a whole button goes on to the next line.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().item_spacing.x = 2.0;
        // The compact toolbar of C# (`Classes="toolbar"`, `Padding="2,2"`, a smaller text than the menus).
        ui.spacing_mut().button_padding = egui::vec2(3.0, 2.0);
        ui.style_mut().override_font_id = Some(egui::FontId::proportional(13.0));
        for f in BARRA {
            match f {
                Ferramenta::Separador => {
                    ui.add(egui::Separator::default().vertical().spacing(4.0));
                }
                Ferramenta::Botao { comando, dica, texto: t, icone, .. } => {
                    let ativa = cx.inst.pode(comando);
                    let img = icone.and_then(|i| cx.icones.imagem(ui, i, ativa, cx.inst));
                    let rotulo = texto(*t, cx.inst);
                    let botao = egui::Button::opt_image_and_text(img, (!rotulo.is_empty()).then(|| rotulo.into()))
                        .frame_when_inactive(false);
                    let mut r = ui.add_enabled(ativa, botao);
                    let d = texto(*dica, cx.inst);
                    if !d.is_empty() {
                        r = r.on_hover_text(d);
                    }
                    if r.clicked() {
                        cx.acoes.push(Acao::Comando(comando, None));
                    }
                }
                Ferramenta::Menu { texto: t, icone, ativa, filhos, .. } => {
                    let ativa = cx.inst.livre && cx.verdadeiro(*ativa);
                    let img = icone.and_then(|i| cx.icones.imagem(ui, i, ativa, cx.inst));
                    let rotulo = texto(*t, cx.inst) + " \u{25BE}";
                    // The button is drawn in a child of the toolbar, which does not move it to the next line by
                    // itself: go to the next line when it would not fit.
                    let fonte = egui::TextStyle::Button.resolve(ui.style());
                    let largura_texto = ui.painter().layout_no_wrap(rotulo.clone(), fonte, Color32::BLACK).size().x;
                    let largura = largura_texto
                        + if img.is_some() { 16.0 + ui.spacing().icon_spacing } else { 0.0 }
                        + 2.0 * ui.spacing().button_padding.x;
                    if ui.cursor().min.x + largura > ui.max_rect().right() {
                        ui.end_row();
                    }
                    let botao = egui::Button::opt_image_and_text(img, Some(rotulo.into())).frame_when_inactive(false);
                    ui.add_enabled_ui(ativa, |ui| {
                        egui::containers::menu::MenuButton::from_button(botao)
                            .ui(ui, |ui| desenhar_entradas(ui, filhos, cx));
                    });
                }
            }
        }
    });
}

/// "Ctrl+Shift+B" as an egui shortcut; `None` for a key egui does not know.
pub fn atalho(gesto: &str) -> Option<KeyboardShortcut> {
    let mut modificadores = Modifiers::NONE;
    let mut tecla = None;
    for parte in gesto.split('+') {
        match parte {
            "Ctrl" => modificadores |= Modifiers::COMMAND,
            "Shift" => modificadores |= Modifiers::SHIFT,
            "Alt" => modificadores |= Modifiers::ALT,
            "Escape" => tecla = Some(Key::Escape),
            "Delete" => tecla = Some(Key::Delete),
            "Back" => tecla = Some(Key::Backspace),
            nome => tecla = Key::from_name(nome),
        }
    }
    Some(KeyboardShortcut::new(modificadores, tecla?))
}

/// The key bindings of the window (`Window.KeyBindings`): the commands of the shortcuts pressed in this frame, when no
/// text field has the keyboard. The modifiers must be exactly those of the shortcut, so that Ctrl+Shift+B does not run
/// the command of Ctrl+B when its own is disabled. While a menu or a popup is open (`menu_aberto`), Esc belongs to it
/// (`MainWindow_EscapeKeyDown`); Enter belongs to a button with the focus, which it presses.
pub fn teclas(ctx: &Context, inst: &Instantaneo, acoes: &mut Vec<Acao>, menu_aberto: bool) {
    if ctx.text_edit_focused() || !inst.livre {
        return;
    }
    let com_foco = ctx.memory(|m| m.focused().is_some());
    for (gesto, comando) in TECLAS {
        let Some(a) = atalho(gesto) else { continue };
        if (menu_aberto && a.logical_key == Key::Escape) || (com_foco && a.logical_key == Key::Enter) {
            continue;
        }
        if ctx.input_mut(|i| consumir(i, &a)) && inst.pode(comando) {
            acoes.push(Acao::Comando(comando, None));
        }
    }
}

/// Takes a shortcut pressed in this frame, with exactly its modifiers. The keys of copying and pasting arrive as events
/// of the clipboard (see [`converter_teclas_area_transferencia`]).
fn consumir(i: &mut InputState, a: &KeyboardShortcut) -> bool {
    let ctrl = a.modifiers == Modifiers::COMMAND;
    let mut premido = false;
    i.events.retain(|e| {
        let este = match e {
            Event::Key { key, pressed: true, modifiers, .. } => {
                *key == a.logical_key && modifiers.matches_exact(a.modifiers)
            }
            Event::Copy => ctrl && a.logical_key == Key::C,
            Event::Paste(_) | Event::PasteImage(_) => ctrl && a.logical_key == Key::V,
            _ => false,
        };
        premido |= este;
        !este
    });
    premido
}

/// With a button or another widget that is not a text field in focus (after Tab), the arrow keys scroll the map and do
/// not move the focus as well (`com_setas`); in a menu they move it.
pub fn setas_no_foco(ctx: &Context, com_setas: bool) {
    if ctx.text_edit_focused() {
        return;
    }
    let filtro = egui::EventFilter { horizontal_arrows: com_setas, vertical_arrows: com_setas, ..Default::default() };
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.set_focus_lock_filter(id, filtro);
        }
    });
}

/// Turns the keys of the clipboard into its events, as egui-winit does by itself unless `clipboard_shortcuts` is off.
/// It sends nothing for Ctrl+V when the clipboard of the system is empty, and an item of the event may still be pasted:
/// here Ctrl+V always gives an event, with the text of the clipboard only when a text field has the focus (it comes in
/// the next frame).
pub fn converter_teclas_area_transferencia(ctx: &Context, eventos: &mut Vec<Event>) {
    let windows = cfg!(target_os = "windows");
    eventos.retain_mut(|e| {
        let Event::Key { key, pressed: true, modifiers: m, .. } = e else { return true };
        let key = *key;
        if key == Key::Cut || (m.command_only() && key == Key::X) || (windows && m.shift && key == Key::Delete) {
            *e = Event::Cut;
        } else if key == Key::Copy || (m.command_only() && key == Key::C) || (windows && m.ctrl && key == Key::Insert) {
            *e = Event::Copy;
        } else if key == Key::Paste || (m.command_only() && key == Key::V) || (windows && m.shift && key == Key::Insert)
        {
            if ctx.text_edit_focused() {
                ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
                return false;
            }
            *e = Event::Paste(String::new());
        }
        true
    });
}
