//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CrashDialog.axaml
//! ViewModel CrashDialogViewModel sem correspondente Rust (ligacoes nao resolvidas)
//! Ligacoes sem correspondencia (14):
//!   - L52 CheckBox IsChecked=SendErrorReport -> send_error_report (nao encontrado)
//!   - L73 TextBlock Opacity=DescriptionOpacity -> description_opacity (nao encontrado)
//!   - L81 TextBox Text=UserDescription -> user_description (nao encontrado)
//!   - L81 TextBox Opacity=DescriptionOpacity -> description_opacity (nao encontrado)
//!   - L81 TextBox IsHitTestVisible=SendErrorReport -> send_error_report (nao encontrado)
//!   - L97 TextBlock IsVisible=CanContinue -> can_continue (nao encontrado)
//!   - L102 TextBlock IsVisible=!CanContinue -> can_continue (nao encontrado)
//!   - L109 TextBlock IsVisible=HasRecoverableChanges -> has_recoverable_changes (nao encontrado)
//!   - L119 StackPanel IsVisible=IsSending -> is_sending (nao encontrado)
//!   - L138 Button IsVisible=CanContinue -> can_continue (nao encontrado)
//!   - L138 Button IsDefault=CanContinue -> can_continue (nao encontrado)
//!   - L138 Button IsEnabled=!IsSending -> is_sending (nao encontrado)
//!   - L149 Button IsDefault=!CanContinue -> can_continue (nao encontrado)
//!   - L149 Button IsEnabled=!IsSending -> is_sending (nao encontrado)
//! Handlers de code-behind (3):
//!   - ViewDetailsButton_Click (L58)
//!   - ContinueButton_Click (L138)
//!   - RestartButton_Click (L149)

/// Chave do titulo no `UIText.resx`: CrashDialog_Text.
pub const TITULO: &str = "Purple Pen has crashed";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 580.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 460.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // Grid colunas=[] linhas=[Auto,Auto,Auto,*,Auto,Auto]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.label("An error has occurred. In order to help us fix the problem, please give us any additional information about what caused the error, and send us an error report." /* CrashDialog_introLabel_Text */);
        ui.end_row();
        // Grid colunas=[*,Auto] linhas=[]
        egui::Grid::new("grelha_2").show(ui, |ui| {
            { let mut v = true /* TODO C#: SendErrorReport */; if crate::controlos::caixa_marcar(ui, &mut v, "Send error report" /* CrashDialog_sendReportCheckBox_Text */).changed() { /* TODO C#: SendErrorReport = v */ } }
            if crate::controlos::botao(ui, "View Error Details..." /* CrashDialog_viewDetailsButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=ViewDetailsButton_Click */ }
            ui.end_row();
        });
        ui.end_row();
        ui.label("Please tell us what you did immediately before this error occurred:" /* CrashDialog_descriptionLabel_Text */);
        ui.end_row();
        // AcceptsReturn: caixa de varias linhas
        { let mut t = (String::new() /* TODO C#: UserDescription */).to_string(); if crate::controlos::campo_texto(ui, "descriptionTextBox", &mut t, 200.0, "").changed() { /* TODO C#: UserDescription = t */ } }
        ui.end_row();
        ui.vertical(|ui| {
            if true /* TODO C#: CanContinue */ {
                ui.label("In many cases, you can continue working without problem. You can also restart Purple Pen. If you restart, Purple Pen will attempt to save and restore your current work in progress." /* CrashDialog_explanationLabel_Text */);
            }
            if !true /* TODO C#: !CanContinue */ {
                ui.label("Purple Pen cannot continue running and must be restarted. If you restart, Purple Pen will attempt to save and restore your current work in progress." /* CrashDialog_fatalExplanationLabel_Text */);
            }
            if true /* TODO C#: HasRecoverableChanges */ {
                ui.label("Your unsaved changes have been saved, and will be restored if you restart." /* CrashDialog_recoveryLabel_Text */);
            }
        });
        ui.end_row();
        // Grid colunas=[Auto,*,Auto,Auto] linhas=[]
        egui::Grid::new("grelha_4").show(ui, |ui| {
            if true /* TODO C#: IsSending */ {
                // StackPanel: espacamento 2
                ui.vertical(|ui| {
                    ui.add(egui::ProgressBar::new(0.0)); // TODO Value=?
                    ui.label("Sending error report..." /* CrashDialog_sendingLabel_Text */);
                });
            }
            ui.label(""); // coluna vazia
            if true /* TODO C#: CanContinue */ {
                ui.add_enabled_ui(!true /* TODO C#: !IsSending */, |ui| {
                    if crate::controlos::botao(ui, "Continue Working" /* CrashDialog_continueButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=ContinueButton_Click */ }
                });
            }
            ui.add_enabled_ui(!true /* TODO C#: !IsSending */, |ui| {
                if crate::controlos::botao(ui, "Restart" /* CrashDialog_restartButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=RestartButton_Click */ }
            });
            ui.end_row();
        });
        ui.end_row();
    });
    resultado
}
