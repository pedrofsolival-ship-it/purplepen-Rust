//! The Semi.Avalonia theme of Purple Pen (decision D40) in egui: colors read from the table of the `App.axaml`
//! overrides (`tokens.rs`), sizes of the controls, the type scale, the fonts and the application of all that to the
//! egui visuals, in light mode, dark mode or following the system.

use crate::tokens::{CORES, Variante};
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Visuals,
};
use std::sync::{Arc, OnceLock};

/// Mode chosen by the user (decision D40: light, dark and system).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Modo {
    /// Light theme.
    Claro,
    /// Dark theme.
    Escuro,
    /// Follow the system theme.
    #[default]
    Sistema,
}

/// Sizes of the theme: the overrides of `App.axaml` (checked against `estilo.tsv` by the tests) and the defaults of
/// Semi.Avalonia 12.1.0.1 that the application does not override (read from the loaded theme, `semi-dump.txt`).
pub mod metricas {
    /// `ButtonCornerRadius`, `TextBoxDefaultCornerRadius`, `ToolTipCornerRadius`, `ListBox` and `ComboBox` radius.
    pub const RAIO_CONTROLO: f32 = 8.0;
    /// `MenuItemCornerRadius`, `ListBoxItemCornerRadius`.
    pub const RAIO_ITEM: f32 = 6.0;
    /// `MenuFlyoutCornerRadius`, `ComboBoxPopupBoxCornerRadius`, `RadioButtonCardCornerRadius`.
    pub const RAIO_CARTAO: f32 = 10.0;
    /// `CheckBoxBoxCornerRadius`.
    pub const RAIO_CAIXA: f32 = 5.0;
    /// `ScrollBarThumbCornerRadius`.
    pub const RAIO_BARRA: f32 = 4.0;
    /// Height of a button, text box and combo box (`TextBoxSmallHeight`, `ComboBoxSmallHeight`, `ButtonSmallHeight`: 24).
    pub const ALTURA_CONTROLO: f32 = 24.0;
    /// `ButtonDefaultPadding`, horizontal.
    pub const PREENCHIMENTO_BOTAO: f32 = 12.0;
    /// `CheckBoxBoxWidth` and `RadioButtonIconRadius` (diameter), Semi default.
    pub const LADO_CAIXA: f32 = 16.0;
    /// `RadioButtonGlyphRadius`: diameter of the dot, Semi default.
    pub const PONTO_OPCAO: f32 = 6.0;
    /// `CheckBoxContentMargin`: gap between box and text, Semi default.
    pub const ESPACO_TEXTO: f32 = 8.0;
    /// `SliderTrackWidth`.
    pub const PISTA_DESLIZADOR: f32 = 4.0;
    /// `SliderThumbWidth` and `SliderThumbHeight`.
    pub const BOTAO_DESLIZADOR: f32 = 16.0;
    /// `SliderThumbBorderThickness`.
    pub const BORDA_BOTAO_DESLIZADOR: f32 = 2.0;
    /// `ScrollBarThickness`.
    pub const BARRA_LARGURA: f32 = 8.0;
    /// `ScrollBarMinLength`.
    pub const BARRA_MINIMO: f32 = 24.0;
    /// `ToolTipPadding`, `ToolTipMaxWidth`.
    pub const DICA_PREENCHIMENTO: (f32, f32) = (12.0, 8.0);
    /// `ToolTipMaxWidth`.
    pub const DICA_LARGURA_MAXIMA: f32 = 320.0;
    /// `TabStripItem` padding (App.axaml `10 2`).
    pub const SEPARADOR_PREENCHIMENTO: (f32, f32) = (10.0, 2.0);
    /// Height of the line under the tabs (`TabStrip /template/ Border#PART_BorderSeparator`).
    pub const SEPARADOR_LINHA: f32 = 0.8;
    /// `ListBoxItemDefaultPadding` (App.axaml `8 2`).
    pub const ITEM_LISTA: (f32, f32) = (8.0, 2.0);
    /// `MenuItemPadding` (App.axaml `16 2`).
    pub const ITEM_MENU: (f32, f32) = (16.0, 2.0);
    /// `TreeViewItemIndent`, Semi default.
    pub const RECUO_ARVORE: f32 = 20.0;
    /// `RowHeight` and `ColumnHeaderHeight` of the data grids of the application (24).
    pub const LINHA_GRELHA: f32 = 24.0;
    /// `DataGridCellTextBlockDefaultMargin` (Semi): horizontal margin of the cell text.
    pub const MARGEM_CELULA: f32 = 16.0;
}

/// The type scale of `App.axaml` (`FontSizeCaption` to `FontSizeHeading`).
pub mod tipografia {
    /// `FontSizeCaption`.
    pub const LEGENDA: f32 = 11.0;
    /// `FontSizeSmall`.
    pub const PEQUENO: f32 = 12.0;
    /// `FontSizeToolbar`.
    pub const BARRA: f32 = 12.5;
    /// `FontSizeCompact`: the body text.
    pub const COMPACTO: f32 = 13.0;
    /// `FontSizeLarge`.
    pub const GRANDE: f32 = 15.0;
    /// `FontSizeTitle`.
    pub const TITULO: f32 = 16.0;
    /// `FontSizeHeading`.
    pub const CABECALHO: f32 = 17.0;
    /// All the sizes, with the key of the theme.
    pub const ESCALA: [(&str, f32); 7] = [
        ("FontSizeCaption", LEGENDA),
        ("FontSizeSmall", PEQUENO),
        ("FontSizeToolbar", BARRA),
        ("FontSizeCompact", COMPACTO),
        ("FontSizeLarge", GRANDE),
        ("FontSizeTitle", TITULO),
        ("FontSizeHeading", CABECALHO),
    ];
}

/// The value of a color token for the mode (the mode value, else the common one); `None` when the key is unknown.
pub fn token(escuro: bool, chave: &str) -> Option<u32> {
    let alvo = if escuro { Variante::Escuro } else { Variante::Claro };
    CORES
        .iter()
        .find(|(k, v, _)| *k == chave && *v == alvo)
        .or_else(|| CORES.iter().find(|(k, v, _)| *k == chave && *v == Variante::Comum))
        .map(|(_, _, c)| *c)
}

/// The color of a token as an egui color (magenta when the key is unknown, which the tests exclude).
pub fn token_cor(escuro: bool, chave: &str) -> Color32 {
    argb(token(escuro, chave).unwrap_or(0xFFFF_00FF))
}

/// The color `(r, g, b)` of a token, without the alpha.
pub fn token_rgb(escuro: bool, chave: &str) -> [u8; 3] {
    let c = token(escuro, chave).unwrap_or(0xFFFF_00FF);
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// `0xAARRGGBB` as an egui color (not premultiplied in the table, so converted here).
pub fn argb(c: u32) -> Color32 {
    Color32::from_rgba_unmultiplied((c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8)
}

macro_rules! cores {
    ($($campo:ident = $chave:literal,)*) => {
        /// The colors of one mode, by role.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Cores {
            $(#[doc = $chave] pub $campo: Color32,)*
        }
        impl Cores {
            fn montar(escuro: bool) -> Self {
                Self { $($campo: token_cor(escuro, $chave),)* }
            }
            /// The token keys of the fields, with their colors.
            pub fn pares(&self) -> Vec<(&'static str, Color32)> {
                vec![$(($chave, self.$campo),)*]
            }
        }
    };
}

cores! {
    primary = "SemiColorPrimary",
    primary_hover = "SemiColorPrimaryPointerover",
    primary_active = "SemiColorPrimaryActive",
    primary_light = "SemiColorPrimaryLight",
    primary_light_hover = "SemiColorPrimaryLightPointerover",
    primary_disabled = "SemiColorPrimaryDisabled",
    focus_border = "SemiColorFocusBorder",
    text = "SemiColorText0",
    text_secondary = "SemiColorText1",
    text_tertiary = "SemiColorText2",
    text_disabled = "SemiColorDisabledText",
    danger = "SemiColorDanger",
    warning = "SemiColorWarning",
    accent_text = "AccentText",
    accent_on = "AccentOn",
    chrome_bg = "ChromeBackground",
    panel_bg = "PanelBackground",
    dialog_bg = "DialogBackground",
    input_bg = "InputBackground",
    input_active_bg = "InputActiveBackground",
    border = "DarkGreyBorder",
    border_strong = "BorderStrong",
    hover_bg = "HoverBackground",
    pressed_bg = "PressedBackground",
    selection_bg = "TextSelectionHighlightBackground",
    selection_fg = "TextSelectionForeground",
    button_bg = "ButtonDefaultBackground",
    button_hover_bg = "ButtonDefaultPointeroverBackground",
    button_pressed_bg = "ButtonDefaultPressedBackground",
    button_border = "ButtonDefaultBorderBrush",
    button_hover_border = "ButtonDefaultPointeroverBorderBrush",
    button_pressed_border = "ButtonDefaultPressedBorderBrush",
    button_fg = "ButtonDefaultPrimaryForeground",
    button_disabled_fg = "ButtonDefaultDisabledForeground",
    button_disabled_border = "ButtonDefaultDisabledBorderBrush",
    solid_bg = "ButtonSolidPrimaryBackground",
    solid_hover_bg = "ButtonSolidPrimaryPointeroverBackground",
    solid_pressed_bg = "ButtonSolidPrimaryPressedBackground",
    solid_fg = "ButtonSolidForeground",
    check_bg = "CheckBoxCheckedDefaultBackground",
    check_hover_bg = "CheckBoxCheckedPointeroverBackground",
    check_pressed_bg = "CheckBoxCheckedPressedBackground",
    check_border = "CheckBoxDefaultBorderBrush",
    check_hover_border = "CheckBoxPointeroverBorderBrush",
    radio_uncheck_border = "RadioButtonUncheckIconDefaultBorderBrush",
    radio_uncheck_hover_border = "RadioButtonUncheckIconPointeroverBorderBrush",
    text_box_bg = "TextBoxDefaultBackground",
    text_box_hover_bg = "TextBoxPointeroverBackground",
    text_box_border = "TextBoxDefaultBorderBrush",
    text_box_hover_border = "TextBoxPointeroverBorderBrush",
    text_box_focus_border = "TextBoxFocusBorderBrush",
    placeholder = "TextBoxPlaceholderForeground",
    popup_bg = "MenuFlyoutBackground",
    popup_border = "MenuFlyoutBorderBrush",
    menu_fg = "MenuItemForeground",
    menu_hover_bg = "MenuItemPointeroverBackground",
    menu_pressed_bg = "MenuItemPressedBackground",
    menu_separator = "MenuItemSeparatorBackground",
    list_hover_bg = "ListBoxItemPointeroverBackground",
    list_selected_bg = "ListBoxItemSelectedBackground",
    list_selected_hover_bg = "ListBoxItemSelectedPointeroverBackground",
    list_selected_fg = "ListBoxItemSelectedForeground",
    tab_fg = "TabItemLineHeaderForeground",
    tab_hover_fg = "TabItemLineHeaderPointeroverForeground",
    tab_selected_fg = "TabItemLineHeaderSelectedForeground",
    tab_pipe = "TabItemLinePipeSelectedBackground",
    tab_strip_bg = "TabStripBackground",
    tab_separator = "TabControlSeparatorBorderBrush",
    slider_track_fg = "SliderTrackForeground",
    slider_track_bg = "SliderTrackBackground",
    slider_thumb_bg = "SliderThumbBackground",
    slider_thumb_border = "SliderThumbBorderBrush",
    scroll_thumb = "ScrollBarThumbForeground",
    scroll_thumb_hover = "ScrollBarThumbPointeroverForeground",
    tooltip_bg = "ToolTipBackground",
    tooltip_fg = "ToolTipForeground",
    tooltip_border = "ToolTipBorderBrush",
    error_fg = "ErrorForeground",
    error_box_bg = "ErrorBoxBackground",
    error_box_border = "ErrorBoxBorder",
    warning_accent = "WarningAccent",
    toolbar_hover_bg = "ToolbarHoverBackground",
    toolbar_separator = "ToolbarSeparator",
    status_bar_bg = "StatusBarBackground",
    splitter = "GridSplitterBackground",
    link = "LinkForeground",
}

impl Cores {
    /// The colors of a mode (built once).
    pub fn de(escuro: bool) -> &'static Cores {
        static CACHE: OnceLock<[Cores; 2]> = OnceLock::new();
        let c = CACHE.get_or_init(|| [Cores::montar(false), Cores::montar(true)]);
        &c[usize::from(escuro)]
    }

    /// The colors of the mode of the visuals of `ui`.
    pub fn do_ui(ui: &egui::Ui) -> &'static Cores {
        Cores::de(ui.visuals().dark_mode)
    }
}

/// Installs the fonts: Inter (Regular, Medium and SemiBold) first and Source Sans 3 as the fallback, as the font
/// stack of the C# theme (`fonts:Inter#Inter, ...#Source Sans 3`); the default egui fonts stay behind for the symbols.
/// Families: `Proportional`, `medium` (`FontFamily::Name("medium")`) and `semibold`.
pub fn instalar_fontes(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let ficheiros: [(&str, &'static [u8]); 4] = [
        ("Inter", include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        ("Inter-Medium", include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        ("Inter-SemiBold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        ("SourceSans3", include_bytes!("../assets/fonts/SourceSans3-Regular.ttf")),
    ];
    for (nome, bytes) in ficheiros {
        f.font_data.insert(nome.to_string(), Arc::new(FontData::from_static(bytes)));
    }
    let prop = f.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "SourceSans3".to_string());
    prop.insert(0, "Inter".to_string());
    f.families.insert(FontFamily::Name("medium".into()), vec!["Inter-Medium".into(), "SourceSans3".into()]);
    f.families.insert(FontFamily::Name("semibold".into()), vec!["Inter-SemiBold".into(), "SourceSans3".into()]);
    ctx.set_fonts(f);
}

/// Text of the regular weight at `tamanho`.
pub fn fonte(tamanho: f32) -> FontId {
    FontId::proportional(tamanho)
}

/// Text of the Medium weight (buttons, selected tab).
pub fn fonte_media(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("medium".into()))
}

/// Text of the SemiBold weight (headers, `wizardHeader`).
pub fn fonte_negrito(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("semibold".into()))
}

/// The egui visuals of a mode.
pub fn visuais(escuro: bool) -> Visuals {
    let c = Cores::de(escuro);
    let mut v = if escuro { Visuals::dark() } else { Visuals::light() };
    let controlo = CornerRadius::same(metricas::RAIO_CONTROLO as u8);
    v.override_text_color = Some(c.text);
    v.panel_fill = c.chrome_bg;
    v.window_fill = c.popup_bg;
    v.window_stroke = Stroke::new(1.0, c.popup_border);
    v.window_corner_radius = CornerRadius::same(metricas::RAIO_CARTAO as u8);
    v.menu_corner_radius = CornerRadius::same(metricas::RAIO_CARTAO as u8);
    v.window_shadow =
        Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(if escuro { 90 } else { 38 }) };
    v.popup_shadow = v.window_shadow;
    v.extreme_bg_color = c.input_bg;
    v.text_edit_bg_color = Some(c.text_box_bg);
    v.faint_bg_color = c.hover_bg;
    v.code_bg_color = c.hover_bg;
    v.hyperlink_color = c.link;
    v.warn_fg_color = c.warning_accent;
    v.error_fg_color = c.error_fg;
    v.selection.bg_fill = c.selection_bg;
    v.selection.stroke = Stroke::new(1.0, c.focus_border);
    v.widgets.noninteractive.bg_fill = c.panel_bg;
    v.widgets.noninteractive.weak_bg_fill = c.panel_bg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, c.text);
    v.widgets.noninteractive.corner_radius = controlo;
    // bg_fill of the three states is the scroll bar handle (see `egui::ScrollArea`); weak_bg_fill is the button fill.
    v.widgets.inactive.weak_bg_fill = c.button_bg;
    v.widgets.inactive.bg_fill = c.scroll_thumb;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, c.button_border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, c.text);
    v.widgets.inactive.corner_radius = controlo;
    v.widgets.hovered.weak_bg_fill = c.button_hover_bg;
    v.widgets.hovered.bg_fill = c.scroll_thumb_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, c.button_hover_border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, c.text);
    v.widgets.hovered.corner_radius = controlo;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.weak_bg_fill = c.button_pressed_bg;
    v.widgets.active.bg_fill = c.scroll_thumb_hover;
    v.widgets.active.bg_stroke = Stroke::new(1.0, c.button_pressed_border);
    v.widgets.active.fg_stroke = Stroke::new(1.0, c.text);
    v.widgets.active.corner_radius = controlo;
    v.widgets.active.expansion = 0.0;
    v.widgets.open.weak_bg_fill = c.menu_hover_bg;
    v.widgets.open.bg_fill = c.menu_hover_bg;
    v.widgets.open.bg_stroke = Stroke::new(1.0, c.button_border);
    v.widgets.open.fg_stroke = Stroke::new(1.0, c.text);
    v.widgets.open.corner_radius = CornerRadius::same(metricas::RAIO_ITEM as u8);
    v
}

/// Applies the theme to the context: fonts, type scale, sizes and the visuals of both modes, and the mode.
pub fn aplicar(ctx: &egui::Context, modo: Modo) {
    instalar_fontes(ctx);
    ctx.set_visuals_of(egui::Theme::Light, visuais(false));
    ctx.set_visuals_of(egui::Theme::Dark, visuais(true));
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, fonte(tipografia::PEQUENO)),
            (TextStyle::Body, fonte(tipografia::COMPACTO)),
            (TextStyle::Button, fonte_media(tipografia::COMPACTO)),
            (TextStyle::Heading, fonte_negrito(tipografia::TITULO)),
            (TextStyle::Monospace, FontId::monospace(tipografia::PEQUENO)),
        ]
        .into();
        s.spacing.button_padding = egui::vec2(metricas::PREENCHIMENTO_BOTAO, 3.0);
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.interact_size.y = metricas::ALTURA_CONTROLO;
        s.spacing.menu_margin = Margin::symmetric(4, 4);
        s.spacing.window_margin = Margin::same(12);
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = metricas::BARRA_LARGURA;
        s.spacing.scroll.handle_min_length = metricas::BARRA_MINIMO;
    });
    ctx.set_theme(match modo {
        Modo::Claro => egui::ThemePreference::Light,
        Modo::Escuro => egui::ThemePreference::Dark,
        Modo::Sistema => egui::ThemePreference::System,
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Reads a color of the TSV: `#RRGGBB`, `#AARRGGBB` or `Transparent`.
    fn cor_do_tsv(v: &str) -> u32 {
        if v == "Transparent" {
            return 0;
        }
        let h = v.trim_start_matches('#');
        let n = u32::from_str_radix(h, 16).unwrap_or(0);
        if h.len() == 6 { 0xFF00_0000 | n } else { n }
    }

    fn linhas_do_tsv() -> Vec<Vec<String>> {
        let caminho =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/ui-inventario/out/estilo.tsv");
        let texto = std::fs::read_to_string(&caminho)
            .unwrap_or_else(|e| panic!("estilo.tsv ilegivel em {}: {e}", caminho.display()));
        texto.lines().skip(1).map(|l| l.split('\t').map(str::to_string).collect()).collect()
    }

    fn variante(v: &str) -> Variante {
        match v {
            "Light" => Variante::Claro,
            "Dark" => Variante::Escuro,
            _ => Variante::Comum,
        }
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn tabela_igual_ao_estilo_tsv() {
        let linhas = linhas_do_tsv();
        let cores: Vec<_> = linhas.iter().filter(|l| l[0] == "SolidColorBrush").collect();
        assert_eq!(cores.len(), CORES.len(), "numero de cores");
        for (l, (chave, var, valor)) in cores.iter().zip(CORES) {
            assert_eq!(l[1], *chave);
            assert_eq!(variante(&l[4]), *var, "{chave}");
            assert_eq!(cor_do_tsv(&l[3]), *valor, "{chave} {var:?}");
        }
        let metricas: Vec<_> = linhas
            .iter()
            .filter(|l| matches!(l[0].as_str(), "CornerRadius" | "Thickness" | "x:Double" | "FontWeight"))
            .collect();
        assert_eq!(metricas.len(), crate::tokens::METRICAS.len());
        for (l, (tipo, chave, valor)) in metricas.iter().zip(crate::tokens::METRICAS) {
            assert_eq!((l[0].as_str(), l[1].as_str(), l[3].as_str()), (*tipo, *chave, *valor));
        }
    }

    #[test]
    fn todas_as_cores_usadas_existem_nos_dois_modos() {
        for escuro in [false, true] {
            for (chave, _) in Cores::de(escuro).pares() {
                assert!(token(escuro, chave).is_some(), "{chave} em modo {}", if escuro { "escuro" } else { "claro" });
            }
        }
        assert!(token(false, "ChaveInexistente").is_none());
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn cores_por_funcao_iguais_ao_tsv_nos_dois_modos() {
        // Every color row of the TSV that has a field in `Cores` must give the color of the TSV.
        let linhas = linhas_do_tsv();
        for escuro in [false, true] {
            for (chave, cor) in Cores::de(escuro).pares() {
                let alvo = if escuro { "Dark" } else { "Light" };
                let linha =
                    linhas.iter().find(|l| l[0] == "SolidColorBrush" && l[1] == chave && l[4] == alvo).or_else(|| {
                        linhas.iter().find(|l| l[0] == "SolidColorBrush" && l[1] == chave && l[4] == "default")
                    });
                let esperado = argb(cor_do_tsv(&linha.map(|l| l[3].clone()).unwrap_or_default()));
                assert_eq!(cor, esperado, "{chave} {alvo}");
            }
        }
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn acento_e_escala_tipografica() {
        assert_eq!(token(false, "SemiColorPrimary"), Some(0xFFD3_00CE));
        assert_eq!(token(true, "SemiColorPrimary"), Some(0xFFE0_70DC));
        let linhas = linhas_do_tsv();
        for (chave, tamanho) in tipografia::ESCALA {
            let l = linhas.iter().find(|l| l[1] == chave).map(|l| l[3].clone()).unwrap_or_default();
            assert_eq!(l.parse::<f32>().ok(), Some(tamanho), "{chave}");
        }
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn metricas_do_app_axaml_iguais_ao_tsv() {
        let linhas = linhas_do_tsv();
        let v = |k: &str| linhas.iter().find(|l| l[1] == k).map(|l| l[3].clone()).unwrap_or_default();
        assert_eq!(v("ButtonCornerRadius"), metricas::RAIO_CONTROLO.to_string());
        assert_eq!(v("TextBoxDefaultCornerRadius"), metricas::RAIO_CONTROLO.to_string());
        assert_eq!(v("ToolTipCornerRadius"), metricas::RAIO_CONTROLO.to_string());
        assert_eq!(v("MenuItemCornerRadius"), metricas::RAIO_ITEM.to_string());
        assert_eq!(v("ListBoxItemCornerRadius"), metricas::RAIO_ITEM.to_string());
        assert_eq!(v("MenuFlyoutCornerRadius"), metricas::RAIO_CARTAO.to_string());
        assert_eq!(v("CheckBoxBoxCornerRadius"), metricas::RAIO_CAIXA.to_string());
        assert_eq!(v("ScrollBarThumbCornerRadius"), metricas::RAIO_BARRA.to_string());
        assert_eq!(v("ButtonDefaultPadding"), format!("{} 0", metricas::PREENCHIMENTO_BOTAO));
        assert_eq!(v("ListBoxItemDefaultPadding"), "8 2");
        assert_eq!(v("MenuItemPadding"), "16 2");
        assert_eq!(v("TabItemCardDefaultHeight"), "24");
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn botao_de_ajuda_usa_as_chaves_do_tsv() {
        let l = linhas_do_tsv();
        let tem = |sel: &str, prop: &str, val: &str| {
            l.iter().any(|r| r[0] == "setter" && r[1] == sel && r[2] == prop && r[3] == val)
        };
        let rec = |k: &str| format!("{{DynamicResource {k}}}");
        let ht = "ControlTheme:controls:HelpButton";
        assert!(tem(ht, "Width", "26") && tem(ht, "Height", "26"));
        assert!(
            tem(ht, "Foreground", &rec("SemiColorPrimary")) && tem(ht, "Background", &rec("InputActiveBackground"))
        );
        assert!(tem("^:pointerover", "Foreground", &rec("SemiColorPrimaryPointerover")));
        assert!(tem("^:pointerover", "Background", &rec("MenuItemPointeroverBackground")));
        assert!(tem("^:pressed", "Foreground", &rec("SemiColorPrimaryActive")));
        assert!(tem("^:pressed", "Background", &rec("SemiColorPrimaryLight")));
        assert!(tem("^:disabled", "Foreground", &rec("SemiColorDisabledText")));
        for escuro in [false, true] {
            let c = Cores::de(escuro);
            assert_eq!(c.primary_hover, token_cor(escuro, "SemiColorPrimaryPointerover"));
            assert_eq!(c.menu_hover_bg, token_cor(escuro, "MenuItemPointeroverBackground"));
            assert_eq!(c.primary_light, token_cor(escuro, "SemiColorPrimaryLight"));
            assert_eq!(c.input_active_bg, token_cor(escuro, "InputActiveBackground"));
        }
    }

    #[test]
    fn visuais_claro_e_escuro_usam_o_acento() {
        assert_eq!(visuais(false).selection.stroke.color, argb(0xFFD3_00CE));
        assert_eq!(visuais(true).selection.stroke.color, argb(0xFFE0_70DC));
        assert!(visuais(true).dark_mode && !visuais(false).dark_mode);
    }
}
