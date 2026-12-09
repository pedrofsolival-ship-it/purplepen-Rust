//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/SelectLocationsForMoveDialog.axaml
//! ViewModel Rust: SelectLocationsForMoveDialogViewModel
//! Ligacoes sem correspondencia (23):
//!   - L75 Button IsVisible=ShowConfirmButton -> show_confirm_button (nao encontrado)
//!   - L75 Button IsDefault=ConfirmIsDefault -> confirm_is_default (nao encontrado)
//!   - L82 Button IsVisible=ShowBackButton -> show_back_button (nao encontrado)
//!   - L82 Button IsDefault=BackIsDefault -> back_is_default (nao encontrado)
//!   - L105 Path IsVisible=IsSelectFirstControlStage -> is_select_first_control_stage (nao encontrado)
//!   - L107 TextBlock Classes.active=IsSelectFirstControlStage -> is_select_first_control_stage (nao encontrado)
//!   - L114 Path IsVisible=IsMoveFirstControlStage -> is_move_first_control_stage (nao encontrado)
//!   - L116 TextBlock Classes.active=IsMoveFirstControlStage -> is_move_first_control_stage (nao encontrado)
//!   - L123 Path IsVisible=IsSelectSecondControlStage -> is_select_second_control_stage (nao encontrado)
//!   - L125 TextBlock Classes.active=IsSelectSecondControlStage -> is_select_second_control_stage (nao encontrado)
//!   - L132 Path IsVisible=IsMoveSecondControlStage -> is_move_second_control_stage (nao encontrado)
//!   - L134 TextBlock Classes.active=IsMoveSecondControlStage -> is_move_second_control_stage (nao encontrado)
//!   - L141 Path IsVisible=IsConfirmStage -> is_confirm_stage (nao encontrado)
//!   - L143 TextBlock Classes.active=IsConfirmStage -> is_confirm_stage (nao encontrado)
//!   - L153 Grid IsVisible=ShowOffsets -> show_offsets (nao encontrado)
//!   - L161 TextBlock Text=XOffsetText -> x_offset_text (nao encontrado)
//!   - L167 TextBlock Text=YOffsetText -> y_offset_text (nao encontrado)
//!   - L170 TextBlock IsVisible=ShowScale -> show_scale (nao encontrado)
//!   - L174 TextBlock IsVisible=ShowScale -> show_scale (nao encontrado)
//!   - L174 TextBlock Text=ScaleText -> scale_text (nao encontrado)
//!   - L178 TextBlock IsVisible=ShowRotation -> show_rotation (nao encontrado)
//!   - L182 TextBlock IsVisible=ShowRotation -> show_rotation (nao encontrado)
//!   - L182 TextBlock Text=RotationText -> rotation_text (nao encontrado)
//! Handlers de code-behind (2):
//!   - ConfirmButton_Click (L75)
//!   - CancelButton_Click (L89)

use pp_app_core::dialogs::SelectLocationsForMoveDialogViewModel;

/// Chave do titulo no `UIText.resx`: SelectLocationsForMove_Text.
pub const TITULO: &str = "Move All Controls";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 400.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut SelectLocationsForMoveDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 14
    ui.vertical(|ui| {
        // StackPanel: espacamento 10
        ui.vertical(|ui| {
            // Grid colunas=[Auto,*] linhas=[]
            egui::Grid::new("grelha_1").show(ui, |ui| {
                if true /* TODO C#: IsSelectFirstControlStage */ {
                    // <Path> grafico/ornamento (ver .axaml L105)
                }
                ui.label("Select first control or registration mark to move" /* SelectLocationsForMove_labelFirstControl_Text */);
                ui.end_row();
            });
            // Grid colunas=[Auto,*] linhas=[]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                if true /* TODO C#: IsMoveFirstControlStage */ {
                    // <Path> grafico/ornamento (ver .axaml L114)
                }
                ui.label("Choose new location for first control/mark" /* SelectLocationsForMove_labelFirstNewLocation_Text */);
                ui.end_row();
            });
            if vm.show_second_control_rows() {
                // Grid colunas=[Auto,*] linhas=[]
                egui::Grid::new("grelha_3").show(ui, |ui| {
                    if true /* TODO C#: IsSelectSecondControlStage */ {
                        // <Path> grafico/ornamento (ver .axaml L123)
                    }
                    ui.label("Select second control or registration mark to move" /* SelectLocationsForMove_labelSecondControl_Text */);
                    ui.end_row();
                });
            }
            if vm.show_second_control_rows() {
                // Grid colunas=[Auto,*] linhas=[]
                egui::Grid::new("grelha_4").show(ui, |ui| {
                    if true /* TODO C#: IsMoveSecondControlStage */ {
                        // <Path> grafico/ornamento (ver .axaml L132)
                    }
                    ui.label("Choose new location for second control/mark" /* SelectLocationsForMove_labelSecondNewLocation_Text */);
                    ui.end_row();
                });
            }
            // Grid colunas=[Auto,*] linhas=[]
            egui::Grid::new("grelha_5").show(ui, |ui| {
                if true /* TODO C#: IsConfirmStage */ {
                    // <Path> grafico/ornamento (ver .axaml L141)
                }
                ui.label("Confirm new locations" /* SelectLocationsForMove_labelConfirmLocations_Text */);
                ui.end_row();
            });
        });
        if true /* TODO C#: ShowOffsets */ {
            // Grid colunas=[Auto,Auto] linhas=[Auto,Auto,Auto,Auto]
            egui::Grid::new("grelha_6").show(ui, |ui| {
                ui.label("X Offset:" /* SelectLocationsForMove_labelXOffset_Text */);
                ui.label((String::new() /* TODO C#: XOffsetText */).to_string());
                ui.end_row();
                ui.label("Y Offset:" /* SelectLocationsForMove_labelYOffset_Text */);
                ui.label((String::new() /* TODO C#: YOffsetText */).to_string());
                ui.end_row();
                if true /* TODO C#: ShowScale */ {
                    ui.label("Scale:" /* SelectLocationsForMove_labelScale_Text */);
                }
                if true /* TODO C#: ShowScale */ {
                    ui.label((String::new() /* TODO C#: ScaleText */).to_string());
                }
                ui.end_row();
                if true /* TODO C#: ShowRotation */ {
                    ui.label("Rotation:" /* SelectLocationsForMove_labelRotation_Text */);
                }
                if true /* TODO C#: ShowRotation */ {
                    ui.label((String::new() /* TODO C#: RotationText */).to_string());
                }
                ui.end_row();
            });
        }
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_7").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=EventMoveAllControls.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if true /* TODO C#: ShowConfirmButton */ {
                if crate::controlos::botao(ui, "Confirm" /* SelectLocationsForMove_buttonConfirm_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=ConfirmButton_Click */ }
            }
            if true /* TODO C#: ShowBackButton */ {
                if crate::controlos::botao(ui, "Back" /* SelectLocationsForMove_buttonBack_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.back(); }
            }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
