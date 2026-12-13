//! `PaperSizeControl` (batch 5.5c): the paper size, margins and orientation, in the numbers of the program (hundredths of
//! an inch) shown in millimetres or inches by the culture (`Util.GetDistanceValue`). The standard sizes are in the combo
//! box, followed by "User Defined" (the width and the height can only be edited with it).

use crate::controlos::{anotar, botao_opcao};
use egui::{DragValue, Id, Ui};
use pp_core::printing_abstractions::printing_standards;
use pp_core::util::get_paper_size_text;

/// `MiscText.UserDefined`.
#[allow(non_snake_case)]
pub fn DEFINIDO_PELO_UTILIZADOR() -> &'static str {
    pp_core::textos::misc("UserDefined", "User Defined")
}

/// A text of `PaperSizeControl` in the current language.
fn t(chave: &str, ingles: &'static str) -> &'static str {
    pp_core::textos::ui(chave, ingles)
}

/// The values of the control, hundredths of an inch (`PaperWidth`, `PaperHeight`, `PaperMargin`, `Landscape`, and the
/// four margins of `SeparateMargins`).
pub struct Papel<'a> {
    /// `PaperWidth`.
    pub largura: &'a mut i32,
    /// `PaperHeight`.
    pub altura: &'a mut i32,
    /// `PaperMargin`, used when the margins are not separate.
    pub margem: &'a mut i32,
    /// `Landscape`.
    pub paisagem: &'a mut bool,
    /// `PaperMarginTop`, `Bottom`, `Left` and `Right`, when `SeparateMargins` is true.
    pub margens: Option<[&'a mut i32; 4]>,
}

/// `Util.GetDistanceValue`.
pub fn valor_da_distancia(centesimos: i32, metrico: bool) -> f64 {
    if metrico { f64::from(centesimos) * 25.4 / 100.0 } else { f64::from(centesimos) / 100.0 }
}

/// `Util.GetDistanceFromValue`: `(int)Math.Round(...)`, to even.
pub fn distancia_do_valor(valor: f64, metrico: bool) -> i32 {
    (if metrico { valor * 100.0 / 25.4 } else { valor * 100.0 }).round_ties_even() as i32
}

fn numero(ui: &mut Ui, sal: &str, centesimos: &mut i32, metrico: bool, ativo: bool) -> bool {
    let (decimais, passo, maximo) = if metrico { (1, 1.0, 5000.0) } else { (2, 0.05, 100.0) };
    let mut v = valor_da_distancia(*centesimos, metrico);
    let r = ui.add_enabled(
        ativo,
        DragValue::new(&mut v).range(0.0..=maximo).speed(passo * 0.25).fixed_decimals(decimais).min_decimals(decimais),
    );
    anotar(ui, &format!("campo:{sal}"), r.rect);
    if r.changed() {
        *centesimos = distancia_do_valor(v, metrico);
        true
    } else {
        false
    }
}

/// Draws the control; true when a value changed. `metrico` is `Util.IsCurrentCultureMetric()`.
pub fn desenhar(ui: &mut Ui, sal: &str, metrico: bool, papel: &mut Papel<'_>) -> bool {
    let tamanhos = printing_standards::standard_paper_sizes();
    let mut mudou = false;
    let unidade = if metrico { "mm" } else { "in" };
    let id_manual = Id::unique((sal, "definido"));
    let mut manual = ui.data(|d| d.get_temp::<bool>(id_manual)).unwrap_or(false);
    let padrao = tamanhos.iter().position(|p| {
        let t = p.size_in_hundredths();
        f64::from(t.width).round_ties_even() as i32 == *papel.largura
            && f64::from(t.height).round_ties_even() as i32 == *papel.altura
    });
    // A size that matches a standard one is shown as that standard, unless "User Defined" was chosen.
    let indice = match padrao {
        Some(i) if !manual => i,
        _ => tamanhos.len(),
    };
    let editavel = indice == tamanhos.len();
    // The size list gives way on narrow screens so the whole grid stays in the window.
    let largura_combo = (ui.ctx().content_rect().width() - 400.0).clamp(140.0, 260.0);
    // The size list and the margin are rows of their own, outside the grid: in a column of the grid they would widen
    // the column of the width (or of the labels) to their own width, and the whole control with it.
    ui.horizontal(|ui| {
        ui.label(t("PaperSizeControl_labelPaper_Text", "Size:"));
        let texto = if editavel {
            DEFINIDO_PELO_UTILIZADOR().to_string()
        } else {
            get_paper_size_text(&tamanhos[indice], metrico)
        };
        let mut escolhido = None;
        let combo = egui::ComboBox::from_id_salt((sal, "tamanho")).width(largura_combo).selected_text(texto).show_ui(
            ui,
            |ui| {
                for (k, p) in tamanhos.iter().enumerate() {
                    let t = get_paper_size_text(p, metrico);
                    let r = ui.selectable_label(k == indice, t.clone());
                    anotar(ui, &t, r.rect);
                    if r.clicked() {
                        escolhido = Some(k);
                    }
                }
                let r = ui.selectable_label(editavel, DEFINIDO_PELO_UTILIZADOR());
                anotar(ui, "User Defined", r.rect);
                if r.clicked() {
                    escolhido = Some(tamanhos.len());
                }
            },
        );
        anotar(ui, &format!("combo:{sal}"), combo.response.rect);
        if let Some(k) = escolhido {
            if k < tamanhos.len() {
                let t = tamanhos[k].size_in_hundredths();
                *papel.largura = f64::from(t.width).round_ties_even() as i32;
                *papel.altura = f64::from(t.height).round_ties_even() as i32;
                manual = false;
                mudou = true;
            } else {
                manual = true;
            }
        }
    });
    ui.add_space(6.0);
    egui::Grid::new((sal, "grelha")).num_columns(6).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label(t("PaperSizeControl_labelWidth_Text", "Width:"));
        mudou |= numero(ui, &format!("{sal}-largura"), papel.largura, metrico, editavel);
        ui.label(unidade);
        ui.label(t("PaperSizeControl_labelHeight_Text", "Height:"));
        mudou |= numero(ui, &format!("{sal}-altura"), papel.altura, metrico, editavel);
        ui.label(unidade);
        ui.end_row();
    });
    if papel.margens.is_none() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(t("PaperSizeControl_labelMargin_Text", "Margin (all sides):"));
            mudou |= numero(ui, &format!("{sal}-margem"), papel.margem, metrico, true);
            ui.label(unidade);
        });
    }
    if let Some([cima, baixo, esquerda, direita]) = papel.margens.as_mut() {
        ui.add_space(6.0);
        crate::papel::grupo(ui, t("PaperSizeControl_groupBoxMargins_Text", "Margins"), |ui| {
            egui::Grid::new((sal, "margens")).num_columns(6).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label(t("PaperSizeControl_labelTop_Text", "Top:"));
                mudou |= numero(ui, &format!("{sal}-cima"), cima, metrico, true);
                ui.label(unidade);
                ui.label(t("PaperSizeControl_labelBottom_Text", "Bottom:"));
                mudou |= numero(ui, &format!("{sal}-baixo"), baixo, metrico, true);
                ui.label(unidade);
                ui.end_row();
                ui.label(t("PaperSizeControl_labelLeft_Text", "Left:"));
                mudou |= numero(ui, &format!("{sal}-esquerda"), esquerda, metrico, true);
                ui.label(unidade);
                ui.label(t("PaperSizeControl_labelRight_Text", "Right:"));
                mudou |= numero(ui, &format!("{sal}-direita"), direita, metrico, true);
                ui.label(unidade);
                ui.end_row();
            });
        });
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if botao_opcao(ui, !*papel.paisagem, t("PaperSizeControl_checkBoxPortrait_Text", "Portrait")).clicked()
            && *papel.paisagem
        {
            *papel.paisagem = false;
            mudou = true;
        }
        ui.add_space(10.0);
        if botao_opcao(ui, *papel.paisagem, t("PaperSizeControl_checkBoxLandscape_Text", "Landscape")).clicked()
            && !*papel.paisagem
        {
            *papel.paisagem = true;
            mudou = true;
        }
    });
    ui.data_mut(|d| d.insert_temp(id_manual, manual));
    mudou
}

/// A group box with its title (`GroupBox`).
pub fn grupo<R>(ui: &mut Ui, titulo: &str, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    ui.group(|ui| {
        ui.strong(titulo);
        ui.add_space(4.0);
        conteudo(ui)
    })
    .inner
}
