//! `PageSetupDialog`: the paper size, the four margins and the orientation, in the `PaperSizeControl` with separate
//! margins.

use super::{Estado, cabecalho, metrico, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::PageSetupDialogViewModel;
use pp_ui::papel::{Papel, desenhar as papel};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PageSetupDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("PageSetup_Text", "Page Setup"), 440.0);
    let mut margem = 0;
    papel(
        ui,
        "pageSetup",
        metrico(),
        &mut Papel {
            largura: &mut vm.paper_width,
            altura: &mut vm.paper_height,
            margem: &mut margem,
            paisagem: &mut vm.landscape,
            margens: Some([
                &mut vm.paper_margin_top,
                &mut vm.paper_margin_bottom,
                &mut vm.paper_margin_left,
                &mut vm.paper_margin_right,
            ]),
        },
    );
    rodape(ui, "", crate::t("AboutForm_okButton_Text", "OK"), true)
}
