//! `SpecialColorChooser` (batch 5.5c): a combo box of the preset colors with a swatch each, and the button "Change
//! Color..." that opens the color chooser dialog. The control does not open the dialog (a view of the application does,
//! on a helper thread): it answers with the CMYK color that the dialog starts from.

use crate::controlos::{EstiloBotao, anotar, botao};
use egui::{Color32, Sense, Stroke, StrokeKind, Ui, vec2};
use pp_core::color::CmykColor;
use pp_core::special_color::{ColorKind, SpecialColor};
use pp_core::swop_color_converter::SwopColorConverter;

/// A text of the control in the current language.
fn t(chave: &str, ingles: &'static str) -> &'static str {
    pp_core::textos::ui(chave, ingles)
}

/// The RGB color of a CMYK color for the swatches (`SwopColorConverter.ToColor`).
pub fn rgb_de(cmyk: CmykColor) -> Color32 {
    let c = SwopColorConverter::instance().cmyk_to_rgb_color(cmyk);
    Color32::from_rgb(c.r, c.g, c.b)
}

/// The purple of the swatches when the control has none (`PurpleColor ?? FromCmyk(0.55, 0.85, 0, 0.07)`).
pub const ROXO_POR_OMISSAO: CmykColor = CmykColor::from_cmyk(0.55, 0.85, 0.0, 0.07);

/// The items of the drop-down: the name, the color and the swatch (`BuildColorItems`).
pub fn itens(roxo: CmykColor) -> Vec<(&'static str, SpecialColor, CmykColor)> {
    let c = CmykColor::from_cmyk;
    vec![
        (t("MiscText_Black", "Black"), SpecialColor::BLACK, c(0.0, 0.0, 0.0, 1.0)),
        (t("MiscText_Purple", "Purple"), SpecialColor::UPPER_PURPLE, roxo),
        (t("MiscText_LowerPurple", "Lower Purple"), SpecialColor::LOWER_PURPLE, roxo),
        (t("MiscText_Red", "Red"), SpecialColor::new_custom(c(0.0, 1.0, 1.0, 0.0)), c(0.0, 1.0, 1.0, 0.0)),
        (t("MiscText_Yellow", "Yellow"), SpecialColor::new_custom(c(0.0, 0.0, 1.0, 0.0)), c(0.0, 0.0, 1.0, 0.0)),
        (t("MiscText_Green", "Green"), SpecialColor::new_custom(c(1.0, 0.0, 1.0, 0.0)), c(1.0, 0.0, 1.0, 0.0)),
        (t("MiscText_LightBlue", "Light Blue"), SpecialColor::new_custom(c(1.0, 0.0, 0.0, 0.0)), c(1.0, 0.0, 0.0, 0.0)),
        (t("MiscText_DarkBlue", "Dark Blue"), SpecialColor::new_custom(c(1.0, 1.0, 0.0, 0.0)), c(1.0, 1.0, 0.0, 0.0)),
    ]
}

/// The CMYK color of a special color (the purples take `roxo`).
pub fn cmyk_de(cor: SpecialColor, roxo: CmykColor) -> CmykColor {
    match cor.kind {
        ColorKind::UpperPurple | ColorKind::LowerPurple => roxo,
        ColorKind::Custom => cor.custom_color.unwrap_or(CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0)),
        ColorKind::Black => CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0),
    }
}

fn amostra(ui: &mut Ui, cor: CmykColor) {
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 14.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, rgb_de(cor));
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        StrokeKind::Inside,
    );
}

/// Draws the control; `Some(start)` when the color dialog must open, seeded with `start`. A preset chosen from the
/// list is written to `cor` at once.
pub fn desenhar(ui: &mut Ui, sal: &str, cor: &mut Option<SpecialColor>, roxo: CmykColor) -> Option<CmykColor> {
    let atual = cor.unwrap_or(SpecialColor::BLACK);
    let lista = itens(roxo);
    let predefinido = lista.iter().position(|(_, c, _)| *c == atual);
    let personalizada = t("MiscText_CustomColor", "Custom Color");
    let mut abrir = None;
    ui.horizontal(|ui| {
        let (nome, amostra_atual) = match predefinido {
            Some(i) => (lista[i].0, cmyk_de(atual, roxo)),
            None => (personalizada, cmyk_de(atual, roxo)),
        };
        let combo = egui::ComboBox::from_id_salt((sal, "cor")).width(190.0).height(300.0).selected_text(nome).show_ui(
            ui,
            |ui| {
                for (k, (n, c, s)) in lista.iter().enumerate() {
                    let r = ui
                        .horizontal(|ui| {
                            amostra(ui, *s);
                            ui.selectable_label(predefinido == Some(k), *n)
                        })
                        .inner;
                    anotar(ui, n, r.rect);
                    if r.clicked() {
                        *cor = Some(*c);
                    }
                }
                let r = ui
                    .horizontal(|ui| {
                        if predefinido.is_none() {
                            amostra(ui, amostra_atual);
                        }
                        ui.selectable_label(predefinido.is_none(), personalizada)
                    })
                    .inner;
                anotar(ui, personalizada, r.rect);
                if r.clicked() && predefinido.is_some() {
                    abrir = Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0));
                }
            },
        );
        anotar(ui, &format!("combo:{sal}"), combo.response.rect);
        let mudar = t("LinePropertiesDialog_buttonChangeColor_Text", " Change Color...");
        if botao(ui, mudar, EstiloBotao::Normal).clicked() {
            abrir = Some(if atual.kind == ColorKind::Custom {
                atual.custom_color.unwrap_or(CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0))
            } else {
                CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0)
            });
        }
    });
    abrir
}
