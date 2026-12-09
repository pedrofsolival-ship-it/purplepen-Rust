//! `PunchCardLayoutDialog`: the number of rows and columns of the boxes of a punch card and the order in which they are
//! filled (four exclusive options drawn as pictures).

use super::{Estado, cabecalho, grupo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{Sense, TextureHandle, TextureOptions, Ui, vec2};
use pp_app_core::dialogs::PunchCardLayoutDialogViewModel;
use pp_ui::controlos::{anotar, botao_opcao};
use std::sync::Arc;

/// The pictures of the orders (`Assets/Images/Punch*.png` of C#).
const IMAGENS: [(&str, &[u8]); 4] = [
    ("LRBT", include_bytes!("../../../../assets/Images/PunchLRBT.png")),
    ("RLBT", include_bytes!("../../../../assets/Images/PunchRLBT.png")),
    ("LRTB", include_bytes!("../../../../assets/Images/PunchLRTB.png")),
    ("RLTB", include_bytes!("../../../../assets/Images/PunchRLTB.png")),
];

#[derive(Default)]
struct Local {
    texturas: Vec<TextureHandle>,
}

fn carregar(ui: &Ui, local: &mut Local) {
    if local.texturas.len() == IMAGENS.len() {
        return;
    }
    local.texturas = IMAGENS
        .iter()
        .filter_map(|(nome, bytes)| {
            let cor = crate::menus::descodificar_png(bytes)?;
            Some(ui.ctx().load_texture(format!("pp-punch-{nome}"), cor, TextureOptions::LINEAR))
        })
        .collect();
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PunchCardLayoutDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("PunchcardLayoutDialog_Text", "Punch Card Layout"), 300.0);
    carregar(ui, est.local::<Local>());
    grupo(ui, crate::t("PunchcardLayoutDialog_sizeGroupBox_Text", "Size"), |ui| {
        egui::Grid::new("grelhaTamanho").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(crate::t("PunchcardLayoutDialog_rowsLabel_Text", "Rows:"));
            ui.add(egui::DragValue::new(&mut vm.boxes_down).range(1..=20));
            ui.end_row();
            ui.label(crate::t("PunchcardLayoutDialog_columnsLabel_Text", "Columns:"));
            ui.add(egui::DragValue::new(&mut vm.boxes_across).range(3..=20));
            ui.end_row();
        });
    });
    ui.add_space(8.0);
    let texturas: Vec<egui::TextureId> = est.local::<Local>().texturas.iter().map(|t| t.id()).collect();
    grupo(ui, crate::t("PunchcardLayoutDialog_boxOrderGroupBox_Text", "Box Order"), |ui| {
        let ordens = [
            ("LRBT", vm.is_order_lrbt),
            ("RLBT", vm.is_order_rlbt),
            ("LRTB", vm.is_order_lrtb),
            ("RLTB", vm.is_order_rltb),
        ];
        let mut escolhida = None;
        egui::Grid::new("grelhaOrdem").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            for (k, (nome, marcada)) in ordens.iter().enumerate() {
                ui.horizontal(|ui| {
                    let r = botao_opcao(ui, *marcada, "");
                    anotar(ui, &format!("Box order {nome}"), r.rect);
                    let mut clicou = r.clicked();
                    if let Some(id) = texturas.get(k) {
                        let imagem = ui.add(egui::Image::new((*id, vec2(90.0, 54.0))).sense(Sense::click()));
                        clicou |= imagem.clicked();
                    }
                    if clicou {
                        escolhida = Some(*nome);
                    }
                });
                if k % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        if let Some(nome) = escolhida {
            vm.is_order_lrbt = nome == "LRBT";
            vm.is_order_rlbt = nome == "RLBT";
            vm.is_order_lrtb = nome == "LRTB";
            vm.is_order_rltb = nome == "RLTB";
        }
    });
    rodape(ui, "PunchCardLayout.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
