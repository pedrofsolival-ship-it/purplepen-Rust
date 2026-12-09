//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/TextPropertiesDialog.axaml
//! ViewModel Rust: TextPropertiesDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (14):
//!   - OkButton_Click (L51)
//!   - CancelButton_Click (L58)
//!   - EventTitleMenuItem_Click (L108)
//!   - CourseNameMenuItem_Click (L110)
//!   - CoursePartMenuItem_Click (L112)
//!   - VariationMenuItem_Click (L114)
//!   - CourseLengthMenuItem_Click (L116)
//!   - CourseClimbMenuItem_Click (L118)
//!   - ClassListMenuItem_Click (L120)
//!   - PrintScaleMenuItem_Click (L122)
//!   - RelayTeamMenuItem_Click (L124)
//!   - RelayLegMenuItem_Click (L126)
//!   - FileNameMenuItem_Click (L128)
//!   - MapFileNameMenuItem_Click (L130)
//! Elementos sem equivalente automatico: MenuFlyout, PathIcon, avutil:SkiaDrawingView, views:SpecialColorChooser

use pp_app_core::dialogs::TextPropertiesDialogViewModel;

/// Chave do titulo no `UIText.resx`: (literal).
pub const TITULO: &str = "{Binding DialogTitle}";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 410.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 560.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut TextPropertiesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label((vm.usage_text).to_string());
    // Dock=Top
    ui.group(|ui| { ui.strong("Text" /* ChangeText_groupBox3_Text */);
        // StackPanel: espacamento 6
        ui.vertical(|ui| {
            crate::controlos::campo_texto(ui, "textBoxMain", &mut vm.user_text, 200.0, "");
            if vm.allow_special_text_insert {
                if crate::controlos::botao(ui, "Insert Special Text" /* ChangeText_insertSpecialButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO sem comando */ }
            }
        });
    });
    ui.group(|ui| { ui.strong("Appearance" /* ChangeText_groupBox1_Text */);
        // Grid colunas=[Auto,*,Auto,Auto] linhas=[Auto,*,Auto,Auto]
        egui::Grid::new("grelha_2").show(ui, |ui| {
            ui.label("Font:" /* ChangeText_label1_Text */);
            // ColumnSpan=2
            for (k, fila) in TextPropertiesDialogViewModel::font_names().iter().enumerate() {
                if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &format!("{:?}", fila) /* TODO sem ItemTemplate */, 0.0).clicked() { /* TODO SelectedIndex */ }
            }
            ui.label(""); // coluna vazia
            crate::controlos::caixa_marcar(ui, &mut vm.font_bold, "Bold" /* ChangeText_checkBoxBold_Text */);
            ui.end_row();
            ui.label(""); // coluna vazia
            ui.label(""); // coluna vazia
            ui.label(""); // coluna vazia
            crate::controlos::caixa_marcar(ui, &mut vm.font_italic, "Italic" /* ChangeText_checkBoxItalic_Text */);
            ui.end_row();
            ui.label("Color:" /* ChangeText_label2_Text */);
            // ColumnSpan=3
            // TODO controlo <views:SpecialColorChooser> (L174): ver esqueleto proprio ou controlo egui equivalente
            ui.end_row();
            ui.label("Size:" /* ChangeText_label3_Text */);
            // StackPanel: espacamento 4
            ui.horizontal(|ui| {
                ui.add_enabled_ui(vm.is_font_size_enabled(), |ui| {
                    ui.add(egui::DragValue::new(&mut vm.font_size).range(0.1..=1000));
                });
                ui.add_enabled_ui(vm.is_font_size_enabled(), |ui| {
                    ui.label("mm" /* ChangeText_labelFontSizeMm_Text */);
                });
            });
            ui.label(""); // coluna vazia
            crate::controlos::caixa_marcar(ui, &mut vm.font_size_automatic, "Automatic" /* ChangeText_checkBoxAutoFontSize_Text */);
            ui.end_row();
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_3").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic={Binding HelpTopic}
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            ui.add_enabled_ui(vm.is_ok_enabled(), |ui| {
                if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            });
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    // Dock=Bottom
    ui.group(|ui| { ui.strong("Sample" /* ChangeText_groupBox2_Text */);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            // TODO controlo <avutil:SkiaDrawingView> (L76): ver esqueleto proprio ou controlo egui equivalente
        });
    });
    resultado
}
