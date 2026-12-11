//! `CrashDialog` ("Purple Pen has crashed"): what happened, the "Send error report" box with "View Error Details...", the
//! box where the user describes what they did, what happens next, and the buttons "Continue Working" (only when the
//! program can continue) and "Restart". "View Error Details..." opens the details dialog on top of this one, from a helper
//! thread. The dialog fills the view model and the caller reads `result`, `send_error_report` and
//! `user_description`; the report is saved and a filled-in issue opens on GitHub (`crate::relatorio_erro`). Closing the dialog without a choice (Esc) leaves the
//! result `ContinueWithoutSending`, as the window close button does in C#.

use super::{Estado, caixa_texto, lancar, trazer_de_volta};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, RichText, Ui, vec2};
use pp_app_core::dialogs::{CrashDialogViewModel, ErrorDetailsDialogViewModel};
use pp_core::services::DialogService;
use pp_ui::controlos::{EstiloBotao, botao, caixa_marcar, enter_reservado};
use std::sync::Arc;

/// The width of the content (`Width` 580 and `Margin` 16).
const LARGURA: f32 = 548.0;

/// `CrashDialog_introLabel_Text`.
#[allow(non_snake_case)]
fn INTRODUCAO() -> &'static str {
    crate::t(
        "CrashDialog_introLabel_Text",
        "An error has occurred. In order to help us fix the problem, please give us any additional information about what caused the error, and send us an error report.",
    )
}
/// `CrashDialog_descriptionLabel_Text`.
#[allow(non_snake_case)]
fn DESCRICAO() -> &'static str {
    crate::t("CrashDialog_descriptionLabel_Text", "Please tell us what you did immediately before this error occurred:")
}
/// `CrashDialog_descriptionTextBox_Watermark`.
#[allow(non_snake_case)]
fn MARCA() -> &'static str {
    crate::t(
        "CrashDialog_descriptionTextBox_Watermark",
        "Give as much detail as possible as to what you were doing and what might have triggered the error.",
    )
}
/// `CrashDialog_explanationLabel_Text`.
#[allow(non_snake_case)]
fn EXPLICACAO() -> &'static str {
    crate::t(
        "CrashDialog_explanationLabel_Text",
        "In many cases, you can continue working without problem. You can also restart Purple Pen. If you restart, Purple Pen will attempt to save and restore your current work in progress.",
    )
}
/// `CrashDialog_fatalExplanationLabel_Text`.
#[allow(non_snake_case)]
fn EXPLICACAO_FATAL() -> &'static str {
    crate::t(
        "CrashDialog_fatalExplanationLabel_Text",
        "Purple Pen cannot continue running and must be restarted. If you restart, Purple Pen will attempt to save and restore your current work in progress.",
    )
}
/// `CrashDialog_recoveryLabel_Text`.
#[allow(non_snake_case)]
fn RECUPERACAO() -> &'static str {
    crate::t(
        "CrashDialog_recoveryLabel_Text",
        "Your unsaved changes have been saved, and will be restored if you restart.",
    )
}

/// What happens to the report (not in C#: there it is posted to the server of the original Purple Pen).
#[allow(non_snake_case)]
fn NOTA_RELATORIO() -> &'static str {
    crate::t(
        "CrashDialog_reportNoteLabel_Text",
        "The report is saved to a file, and GitHub opens in your browser with the report filled in. Nothing is sent until you review it and submit it there.",
    )
}

/// The view; `Some(true)` when "Continue Working" or "Restart" was chosen (see `result`), `Some(false)` when the dialog was
/// closed without a choice.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CrashDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    trazer_de_volta(ui, est, vm);
    ui.set_width(LARGURA);
    ui.label(RichText::new(crate::t("CrashDialog_Text", "Purple Pen has crashed")).strong());
    ui.add_space(8.0);
    ui.add(egui::Label::new(RichText::new(INTRODUCAO()).strong()).wrap());
    ui.add_space(14.0);
    let livre = !est.ocupado() && !vm.is_sending;
    ui.add_enabled_ui(livre, |ui| {
        ui.horizontal(|ui| {
            caixa_marcar(
                ui,
                &mut vm.send_error_report,
                crate::t("CrashDialog_sendReportCheckBox_Text", "Send error report"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if botao(
                    ui,
                    crate::t("CrashDialog_viewDetailsButton_Text", "View Error Details..."),
                    EstiloBotao::Normal,
                )
                .clicked()
                {
                    // `details.ShowDialog(this)`: a modal dialog opens from a helper thread.
                    lancar(est, srv, vm, |copia, srv| {
                        srv.show_dialog(&mut ErrorDetailsDialogViewModel::new(copia.exception_text()));
                    });
                }
            });
        });
    });
    ui.add_space(14.0);
    // The description fades out, not hidden, when the box is cleared (`DescriptionOpacity`, `IsHitTestVisible`).
    ui.scope(|ui| {
        ui.set_opacity(vm.description_opacity() as f32);
        ui.add_enabled_ui(vm.send_error_report && livre, |ui| {
            // What "Send error report" does in this program (`relatorio_erro`): nothing leaves without the user.
            ui.add(egui::Label::new(NOTA_RELATORIO()).wrap());
            ui.add_space(8.0);
            ui.add(egui::Label::new(DESCRICAO()).wrap());
            ui.add_space(6.0);
            let r = caixa_texto(
                ui,
                "descriptionTextBox",
                &mut vm.user_description,
                vec2(LARGURA, 140.0),
                true,
                false,
                MARCA(),
            );
            if !est.iniciado {
                // `InitialFocus`: typing what happened is the one thing only the user can do.
                est.iniciado = true;
                r.request_focus();
            }
            if r.has_focus() {
                pp_ui::controlos::reservar_enter(ui.ctx());
            }
        });
    });
    ui.add_space(14.0);
    ui.add(egui::Label::new(if vm.can_continue { EXPLICACAO() } else { EXPLICACAO_FATAL() }).wrap());
    if vm.has_recoverable_changes {
        ui.add_space(6.0);
        ui.add(egui::Label::new(RECUPERACAO()).wrap());
    }
    ui.add_space(16.0);
    let mut fim = None;
    ui.horizontal(|ui| {
        if vm.is_sending {
            ui.vertical(|ui| {
                ui.add(egui::ProgressBar::new(0.0).animate(true).desired_width(140.0).desired_height(8.0));
                ui.label(crate::t("CrashDialog_sendingLabel_Text", "Sending error report..."));
            });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(livre, |ui| {
                let (estilo_continuar, estilo_reiniciar) = if vm.can_continue {
                    (EstiloBotao::Primario, EstiloBotao::Normal)
                } else {
                    (EstiloBotao::Normal, EstiloBotao::Primario)
                };
                if botao(ui, crate::t("CrashDialog_restartButton_Text", "Restart"), estilo_reiniciar).clicked() {
                    vm.restart();
                    fim = Some(true);
                }
                if vm.can_continue
                    && botao(ui, crate::t("CrashDialog_continueButton_Text", "Continue Working"), estilo_continuar)
                        .clicked()
                {
                    vm.continue_working();
                    fim = Some(true);
                }
            });
        });
    });
    // Enter chooses the default button: "Continue Working", or "Restart" when the program cannot continue.
    if fim.is_none() && livre && !enter_reservado(ui.ctx()) && ui.input(|i| i.key_pressed(Key::Enter)) {
        if vm.can_continue {
            vm.continue_working();
        } else {
            vm.restart();
        }
        fim = Some(true);
    }
    fim
}
