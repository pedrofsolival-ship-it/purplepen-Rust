//! The egui views of the dialogs of batches 5.5b to 5.5f (`AvPurplePen/Views/Dialogs/*.axaml.cs`): one file per
//! dialog, each with a `desenhar` function that reads and writes only its view model (the dialogs never call the
//! controller: the view models that need it lock it on a helper thread, see [`lancar`]) and answers `Some(ok)` when
//! the dialog closes. [`desenhar`] is the `ViewLocator` of this module: it finds the view by the type of the view model.
//!
//! The common parts: the footer with the help button, OK and Cancel ([`rodape`]), the combo boxes, the error message
//! (a message box opened from a helper thread, [`erro`]) and the state kept between frames ([`Estado`]).

pub mod about;
pub mod add_course;
pub mod add_text_line;
pub mod add_variation;
pub mod all_controls_properties;
pub mod amostra;
pub mod auto_numbering;
pub mod change_all_codes;
pub mod change_course_order;
pub mod change_printer;
pub mod change_special_courses;
pub mod color_chooser;
pub mod course_appearance;
pub mod course_load;
pub mod course_part_properties;
pub mod crash;
pub mod create_gpx;
pub mod create_image_files;
pub mod create_kml_files;
pub mod create_livelox;
pub mod create_ocad_files;
pub mod create_pdf_courses;
pub mod create_route_gadget;
pub mod custom_symbol_text;
pub mod enter_symbol_text;
pub mod error_details;
pub mod event_file;
pub mod html_simples;
pub mod leg_assignments;
pub mod license;
pub mod line_properties;
pub mod map_issue_choice;
pub mod missing_fonts;
pub mod move_all_controls;
pub mod move_control_choice;
pub mod new_event_wizard;
pub mod non_printable_objects;
pub mod overwriting_files;
pub mod page_setup;
pub mod pasta;
pub mod pdf_conversion_in_progress;
pub mod print_courses;
pub mod print_descriptions;
pub mod print_preview;
pub mod print_punches;
pub mod punch_card_layout;
pub mod punch_pattern;
pub mod relatorio;
pub mod report_dialog;
pub mod select_locations_for_move;
pub mod select_variations;
pub mod set_print_area;
pub mod switch_language;
pub mod team_variations;
pub mod text_properties;
pub mod unused_controls;
pub mod update_available;
pub mod view_additional_courses;

use crate::dialogos::ServicoDialogos;
use crate::seletor_percursos::SeletorPercursos;
use egui::{Align, Key, Layout, RichText, Ui};
use pp_app_core::dialogs::*;
use pp_core::services::DialogService;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda};
use std::any::Any;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// `MiscText.BadScale`.
#[allow(non_snake_case)]
pub fn MA_ESCALA() -> &'static str {
    crate::t("MiscText_BadScale", "The print scale must be a number between 100 and 100,000.")
}
/// `MiscText.BadLoad`.
#[allow(non_snake_case)]
pub fn MA_CARGA() -> &'static str {
    crate::t("MiscText_BadLoad", "The load for a course must be an integer 0-999999, or blank.")
}
/// `MiscText.DuplicateCode`.
#[allow(non_snake_case)]
pub fn CODIGO_REPETIDO() -> &'static str {
    crate::t("MiscText_DuplicateCode", "The code \"{0}\" is used more than once.")
}

/// The state of a dialog that is kept between frames.
#[derive(Default)]
pub struct Estado {
    /// The selected row of a list or table.
    pub selecao: Option<usize>,
    /// The opening of the dialog was done (the `Opened` event).
    pub iniciado: bool,
    /// The course selector of the dialogs that have one (it also serves the printing dialogs).
    pub percursos: Option<Box<SeletorPercursos>>,
    /// The result of a view model sent to a helper thread (see [`lancar`]).
    pub tarefa: Option<Receiver<Box<dyn Any + Send>>>,
    /// The folder chooser of the dialogs that ask for a folder.
    pub pasta: pasta::PastaAberta,
    /// The state that only one dialog uses (see [`Estado::local`]).
    pub extra: Option<Box<dyn Any + Send>>,
    /// The picture of the sample of the dialogs that draw one, with the key that it was drawn for.
    pub amostra: Option<(String, egui::TextureHandle)>,
    /// The view model of an owned dialog as it is shared with its caller (set by the host of the owned dialogs), for
    /// the tasks of [`Estado::trabalho`].
    pub partilhado: Option<Arc<Mutex<dyn Any + Send>>>,
    /// The tasks for the worker thread of the main window ([`crate::nucleo`]) asked by an owned dialog in this frame,
    /// in order; the host sends them after the frame (the view never locks the controller).
    pub trabalho: Vec<crate::nucleo::Tarefa>,
}

impl Estado {
    /// The state of one dialog, made with `Default` the first time.
    #[allow(clippy::expect_used)] // the box was just replaced by one of the type `T` when it was not
    pub fn local<T: Default + Send + 'static>(&mut self) -> &mut T {
        if !self.extra.as_ref().is_some_and(|e| e.is::<T>()) {
            self.extra = Some(Box::new(T::default()));
        }
        self.extra.as_mut().and_then(|e| e.downcast_mut::<T>()).expect("the state was just made")
    }

    /// True while a helper thread works on the view model.
    pub fn ocupado(&self) -> bool {
        self.tarefa.is_some()
    }
}

/// Runs `f` on a helper thread with a copy of the view model (the methods of the view models that lock the controller
/// or open dialogs cannot run on the thread of the interface); the copy comes back with [`receber`].
pub fn lancar<T: Clone + Send + 'static, R: Send + 'static>(
    estado: &mut Estado,
    servico: &Arc<ServicoDialogos>,
    vm: &T,
    f: impl FnOnce(&mut T, &ServicoDialogos) -> R + Send + 'static,
) {
    let mut copia = vm.clone();
    let servico = Arc::clone(servico);
    let (envio, rececao) = channel();
    std::thread::spawn(move || {
        let r = f(&mut copia, &servico);
        let _ = envio.send(Box::new((copia, r)) as Box<dyn Any + Send>);
        servico.acordar();
    });
    estado.tarefa = Some(rececao);
}

/// The view model and the result of the function sent with [`lancar`], when the helper thread has finished.
pub fn receber<T: 'static, R: 'static>(ui: &Ui, estado: &mut Estado) -> Option<(T, R)> {
    let rececao = estado.tarefa.as_ref()?;
    match rececao.try_recv() {
        Ok(caixa) => {
            estado.tarefa = None;
            caixa.downcast::<(T, R)>().ok().map(|b| *b)
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
            None
        }
        Err(_) => {
            estado.tarefa = None;
            None
        }
    }
}

/// Shows an error message box, from a helper thread (the answer is not needed).
pub fn erro(servico: &Arc<ServicoDialogos>, mensagem: String) {
    let servico = Arc::clone(servico);
    std::thread::spawn(move || erro_bloqueante(&servico, mensagem));
}

/// Shows a warning message box, from a helper thread (the answer is not needed).
pub fn aviso(servico: &Arc<ServicoDialogos>, mensagem: String) {
    let servico = Arc::clone(servico);
    std::thread::spawn(move || {
        let mut mb = MessageBoxDialogViewModel {
            message: mensagem,
            buttons: MessageBoxButtons::Ok,
            default_button: MessageBoxButton::Ok,
            icon: MessageBoxIcon::Warning,
            ..MessageBoxDialogViewModel::default()
        };
        servico.show_dialog(&mut mb);
    });
}

/// "Change Printer..." of the printing dialogs (`ChangePrinterCommand`, batch 5.6): on a helper thread, because it
/// lists the printers of the system and shows the dialog that chooses one ([`change_printer`]); the dialog is disabled
/// meanwhile and gets its view model back with [`trazer_de_volta`] (the printer name is read again from the printing).
/// When the printers cannot be listed the error is shown in a message box (batch 6.0).
pub fn mudar_impressora<T: Clone + Send + 'static>(
    estado: &mut Estado,
    servico: &Arc<ServicoDialogos>,
    vm: &T,
    mudar: fn(&T) -> pp_core::printing_abstractions::PrintResult<bool>,
) {
    lancar(estado, servico, vm, move |copia, servico| {
        if let Err(e) = mudar(copia) {
            erro_bloqueante(servico, e.to_string());
        }
    });
}

/// The course selector of the printing, PDF and export dialogs, in its group "Courses" (`CourseSelector` with
/// `ShowAllControls`, no parts, and the variation chooser when `variacoes`). It keeps `selecao` in step with the
/// checks; the event is read from `controlador` (without waiting for it, see [`SeletorPercursos`]).
pub fn percursos(
    ui: &mut Ui,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
    controlador: Option<&pp_app_core::SharedController>,
    selecao: &mut pp_app_core::dialogs::support::CourseSelection,
    variacoes: bool,
) {
    grupo_cheio(ui, crate::t("CreateGpx_coursesGroupBox_Text", "Courses"), |ui| {
        let seletor =
            est.percursos.get_or_insert_with(|| Box::new(SeletorPercursos::configurado(true, false, variacoes, None)));
        match controlador {
            Some(c) => seletor.desenhar(ui, c, selecao, srv),
            None => {
                ui.label(RichText::new("(no event)").weak());
            }
        }
    });
}

/// The "Preview..." of the printing and PDF dialogs (`PreviewCommand`): on a helper thread (the printing locks the
/// controller), `preparar` prints the courses on a recording target and gives the view model of the preview, which the
/// helper thread shows as a dialog and closes (the recording is released) when the user closes it.
pub fn pre_visualizar<T: Clone + Send + 'static>(
    estado: &mut Estado,
    servico: &Arc<ServicoDialogos>,
    vm: &T,
    preparar: fn(
        &T,
        Arc<dyn pp_graphics::graphics_target::GraphicsBitmapLoader>,
    ) -> Option<PrintPreviewDialogViewModel>,
) {
    lancar(estado, servico, vm, move |copia, servico| {
        if let Some(mut pre) = preparar(copia, crate::servicos::servicos_mapa().bitmap_loader) {
            servico.show_dialog(&mut pre);
        }
    });
}

/// The view model that comes back from the helper thread of [`lancar`] (the margins, the layout of the punch cards)
/// takes the place of the one of the dialog; the dialog is disabled while the thread works.
pub fn trazer_de_volta<T: 'static>(ui: &Ui, estado: &mut Estado, vm: &mut T) {
    if let Some((copia, ())) = receber::<T, ()>(ui, estado) {
        *vm = copia;
    }
}

/// `MiscText.NoCoursesSelected`.
#[allow(non_snake_case)]
pub fn NENHUM_PERCURSO() -> &'static str {
    crate::t("MiscText_NoCoursesSelected", "No courses were selected to print.")
}

/// Shows an error message box and waits for it to close (for the helper threads).
pub fn erro_bloqueante(servico: &ServicoDialogos, mensagem: String) {
    let mut mb = MessageBoxDialogViewModel {
        message: mensagem,
        buttons: MessageBoxButtons::Ok,
        default_button: MessageBoxButton::Ok,
        icon: MessageBoxIcon::Error,
        ..MessageBoxDialogViewModel::default()
    };
    servico.show_dialog(&mut mb);
}

/// The explanation of a choice, under its button (`DetailText` of the "title + detail" buttons of the C#), wrapped to
/// the width of the dialog.
pub fn explicacao(ui: &mut Ui, texto: &str) {
    let largura = 440.0_f32.min(largura_disponivel(ui));
    ui.scope(|ui| {
        ui.set_max_width(largura);
        ui.add(egui::Label::new(texto).wrap());
    });
}

/// The title of the window of a dialog and its minimum width.
pub fn cabecalho(ui: &mut Ui, titulo: &str, largura: f32) {
    // Never wider than the window leaves for a dialog (its margins and frame), so that a narrow screen does not
    // scroll sideways only because of this width.
    let maximo = (ui.ctx().content_rect().width() - 40.0).max(200.0);
    ui.set_min_width(largura.min(maximo));
    ui.label(RichText::new(titulo).strong());
    ui.add_space(8.0);
}

/// The width that the window leaves for the content of a dialog: without its margins and frame and, when the dialog
/// scrolls, without the scroll bar.
pub fn largura_disponivel(ui: &Ui) -> f32 {
    let barra = if rodape_esta_fixo(ui.ctx()) { ui.spacing().scroll.allocated_width() } else { 0.0 };
    (ui.ctx().content_rect().width() - 40.0 - barra).max(200.0)
}

/// The footer: the help button on the left, OK and Cancel on the right (`ok` is the text of the default button).
/// Enter chooses OK when it is enabled, Esc chooses Cancel.
pub fn rodape(ui: &mut Ui, ajuda: &str, ok: &str, ok_ativo: bool) -> Option<bool> {
    rodape_extra(ui, ajuda, ok, ok_ativo, |_| ())
}

/// The height of the footer when it is fixed at the bottom of a dialog that scrolls, logical pixels.
pub const ALTURA_RODAPE: f32 = 40.0;

/// The id of the place of the fixed footer of the dialog being drawn.
fn id_rodape_fixo() -> egui::Id {
    egui::Id::unique("pp-rodape-fixo")
}

/// Sets where the footer of the dialog being drawn goes when its content scrolls (`None`: in the content, after it).
pub fn definir_rodape_fixo(ctx: &egui::Context, rect: Option<egui::Rect>) {
    ctx.data_mut(|d| match rect {
        Some(r) => {
            d.insert_temp(id_rodape_fixo(), r);
        }
        None => d.remove::<egui::Rect>(id_rodape_fixo()),
    });
}

/// Below this width of the window the two columns of a dialog go one under the other.
pub const LARGURA_EMPILHAR: f32 = 760.0;

/// The layout of a dialog whose columns are drawn side by side (`horizontal_top`): one under the other when the window
/// is narrower than `largura` (the width the dialog needs with its columns side by side, margins included).
pub fn disposicao_colunas(ctx: &egui::Context, largura: f32) -> Layout {
    if ctx.content_rect().width() < largura { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Min) }
}

/// `ui.columns(2, f)`, except on narrow screens (below [`LARGURA_EMPILHAR`]), where the second column goes under the
/// first, each one with the whole width, so that the dialog does not need to scroll sideways. The place of the second
/// column comes from the height of the first one in the previous frame (the dialog is drawn again when it changes).
pub fn colunas<R>(ui: &mut Ui, f: impl FnOnce(&mut [Ui]) -> R) -> R {
    if ui.ctx().content_rect().width() >= LARGURA_EMPILHAR {
        return ui.columns(2, f);
    }
    let id = ui.scope_id().with("pp-colunas-empilhadas");
    let altura_antes: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0.0);
    let topo = ui.cursor().min;
    let largura = ui.available_width();
    let espaco = ui.spacing().item_spacing.y;
    let filho = |ui: &mut Ui, i: usize, y: f32| {
        ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("pp-coluna", i))
                .max_rect(egui::Rect::from_min_size(egui::pos2(topo.x, y), egui::vec2(largura, f32::INFINITY)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        )
    };
    let primeira = filho(ui, 0, topo.y);
    let segunda = filho(ui, 1, topo.y + altura_antes + espaco);
    let mut colunas = [primeira, segunda];
    let r = f(&mut colunas);
    let altura = colunas[0].min_rect().height();
    if (altura - altura_antes).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(id, altura));
        ui.ctx().request_repaint();
    }
    let total = colunas[0].min_rect().union(colunas[1].min_rect());
    ui.advance_cursor_after_rect(total);
    r
}

/// Whether the dialog being drawn scrolls, with its footer fixed at its bottom (see [`rodape_livre`]).
pub fn rodape_esta_fixo(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<egui::Rect>(id_rodape_fixo())).is_some()
}

/// A footer of free layout (the buttons of a dialog with its own footer): drawn by `f` after the content, or, when the
/// dialog scrolls, fixed at the bottom of the dialog so that its buttons are always visible.
pub fn rodape_livre<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let fixo: Option<egui::Rect> = ui.ctx().data(|d| d.get_temp(id_rodape_fixo()));
    let Some(rect) = fixo else {
        return f(ui);
    };
    let fundo = ui.visuals().window_fill;
    let separador = ui.visuals().widgets.noninteractive.bg_stroke;
    egui::Area::new(ui.scope_id().with("pp-rodape-livre"))
        .order(egui::Order::Tooltip)
        .fixed_pos(rect.min)
        .show(ui.ctx(), |ui| {
            ui.set_width(rect.width());
            ui.set_height(rect.height());
            ui.painter().rect_filled(ui.max_rect(), 0.0, fundo);
            ui.painter().hline(ui.max_rect().x_range(), ui.max_rect().top(), separador);
            ui.add_space(6.0);
            f(ui)
        })
        .inner
}

/// [`rodape`] with more controls on the left, after the help button (the "Preview..." button of the printing dialogs).
/// When the dialog scrolls, the footer is drawn fixed at the bottom of the dialog, so that its buttons are always
/// visible.
pub fn rodape_extra(ui: &mut Ui, ajuda: &str, ok: &str, ok_ativo: bool, extra: impl FnOnce(&mut Ui)) -> Option<bool> {
    let fixo: Option<egui::Rect> = ui.ctx().data(|d| d.get_temp(id_rodape_fixo()));
    if let Some(rect) = fixo {
        let fundo = ui.visuals().window_fill;
        let separador = ui.visuals().widgets.noninteractive.bg_stroke;
        let area = egui::Area::new(ui.scope_id().with("pp-rodape"))
            .order(egui::Order::Tooltip)
            .fixed_pos(rect.min)
            .show(ui.ctx(), |ui| {
                ui.set_width(rect.width());
                ui.set_height(rect.height());
                ui.painter().rect_filled(ui.max_rect(), 0.0, fundo);
                ui.painter().hline(ui.max_rect().x_range(), ui.max_rect().top(), separador);
                ui.add_space(6.0);
                linha_rodape(ui, ajuda, ok, ok_ativo, extra)
            });
        return area.inner;
    }
    ui.add_space(12.0);
    linha_rodape(ui, ajuda, ok, ok_ativo, extra)
}

/// The line of the footer and its keys.
fn linha_rodape(ui: &mut Ui, ajuda: &str, ok: &str, ok_ativo: bool, extra: impl FnOnce(&mut Ui)) -> Option<bool> {
    let mut fim = None;
    ui.horizontal(|ui| {
        if !ajuda.is_empty() && botao_ajuda(ui).clicked() {
            crate::servicos::abrir_url(&format!("http://help.purple-pen.org/{ajuda}"));
        }
        extra(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                fim = Some(false);
            }
            ui.add_enabled_ui(ok_ativo, |ui| {
                if botao(ui, ok, EstiloBotao::Primario).clicked() {
                    fim = Some(true);
                }
            });
        });
    });
    if fim.is_none() {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            fim = Some(false);
        } else if ok_ativo && !pp_ui::controlos::enter_reservado(ui.ctx()) && ui.input(|i| i.key_pressed(Key::Enter)) {
            fim = Some(true);
        }
    }
    fim
}

/// A combo box over fixed items; `indice` is the selected one (`ComboBox.SelectedIndex`).
pub fn combo(ui: &mut Ui, sal: &str, largura: f32, indice: &mut usize, itens: &[&str]) -> bool {
    let mut mudou = false;
    egui::ComboBox::from_id_salt(sal).width(largura).selected_text(itens.get(*indice).copied().unwrap_or("")).show_ui(
        ui,
        |ui| {
            for (k, item) in itens.iter().enumerate() {
                if ui.selectable_label(*indice == k, *item).clicked() && *indice != k {
                    *indice = k;
                    mudou = true;
                }
            }
        },
    );
    mudou
}

/// An editable combo box (`IsEditable="True"`): a text field and a button that offers the items.
pub fn combo_editavel(ui: &mut Ui, sal: &str, texto: &mut String, itens: &[String], largura: f32) -> bool {
    let mut mudou = false;
    ui.horizontal(|ui| {
        if pp_ui::controlos::campo_texto(ui, sal, texto, largura - 28.0, "").changed() {
            mudou = true;
        }
        ui.menu_button("v", |ui| {
            for item in itens {
                if ui.button(item).clicked() {
                    *texto = item.clone();
                    mudou = true;
                    ui.close();
                }
            }
        });
    });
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

/// The result of a view: `None` when the type of the view model has no view here.
pub type Resultado = Option<Option<bool>>;

macro_rules! vistas {
    ($ui:expr, $vm:expr, $est:expr, $srv:expr; $($t:ty => $f:path),* $(,)?) => {
        $(
            if let Some(d) = $vm.downcast_mut::<$t>() {
                return Some($f($ui, d, $est, $srv));
            }
        )*
    };
}

/// Draws the view of the dialog whose view model this is; `None` when it has no view in these batches.
pub fn desenhar(ui: &mut Ui, vm: &mut dyn Any, est: &mut Estado, srv: &Arc<ServicoDialogos>) -> Resultado {
    let resultado = vistas_ordenadas(ui, vm, est, srv);
    // While a helper thread works on the view model the dialog cannot be closed, neither cancelled nor accepted (the
    // copy that it brings back and the dialogs that it may open would have no owner); the views also disable OK, but
    // this does not depend on them (batch 5.7-2a).
    if est.ocupado() && matches!(resultado, Some(Some(_))) {
        return Some(None);
    }
    resultado
}

fn vistas_ordenadas(ui: &mut Ui, vm: &mut dyn Any, est: &mut Estado, srv: &Arc<ServicoDialogos>) -> Resultado {
    vistas!(ui, vm, est, srv;
        AddCourseDialogViewModel => add_course::desenhar,
        AddVariationDialogViewModel => add_variation::desenhar,
        CoursePartPropertiesDialogViewModel => course_part_properties::desenhar,
        ChangeCourseOrderDialogViewModel => change_course_order::desenhar,
        ChangeSpecialCoursesDialogViewModel => change_special_courses::desenhar,
        ViewAdditionalCoursesDialogViewModel => view_additional_courses::desenhar,
        CourseLoadDialogViewModel => course_load::desenhar,
        SelectVariationsDialogViewModel => select_variations::desenhar,
        TeamVariationsDialogViewModel => team_variations::desenhar,
        LegAssignmentsDialogViewModel => leg_assignments::desenhar,
        AllControlsPropertiesDialogViewModel => all_controls_properties::desenhar,
        ChangeAllCodesDialogViewModel => change_all_codes::desenhar,
        AutoNumberingDialogViewModel => auto_numbering::desenhar,
        MoveAllControlsDialogViewModel => move_all_controls::desenhar,
        MoveControlChoiceDialogViewModel => move_control_choice::desenhar,
        SelectLocationsForMoveDialogViewModel => select_locations_for_move::desenhar,
        UnusedControlsDialogViewModel => unused_controls::desenhar,
        MapIssueChoiceDialogViewModel => map_issue_choice::desenhar,
        PunchPatternDialogViewModel => punch_pattern::desenhar,
        EventFileDialogViewModel => event_file::desenhar,
        NewEventWizardViewModel => new_event_wizard::desenhar,
        NonPrintableObjectsDialogViewModel => non_printable_objects::desenhar,
        MissingFontsDialogViewModel => missing_fonts::desenhar,
        PageSetupDialogViewModel => page_setup::desenhar,
        SetPrintAreaDialogViewModel => set_print_area::desenhar,
        ColorChooserDialogViewModel => color_chooser::desenhar,
        AddTextLineDialogViewModel => add_text_line::desenhar,
        TextPropertiesDialogViewModel => text_properties::desenhar,
        LinePropertiesDialogViewModel => line_properties::desenhar,
        CourseAppearanceDialogViewModel => course_appearance::desenhar,
        CustomSymbolTextDialogViewModel => custom_symbol_text::desenhar,
        EnterSymbolTextDialogViewModel => enter_symbol_text::desenhar,
        ReportDialogViewModel => report_dialog::desenhar,
        PrintCoursesDialogViewModel => print_courses::desenhar,
        PrintDescriptionsDialogViewModel => print_descriptions::desenhar,
        PrintPunchesDialogViewModel => print_punches::desenhar,
        PunchCardLayoutDialogViewModel => punch_card_layout::desenhar,
        PrintPreviewDialogViewModel => print_preview::desenhar,
        CreatePdfCoursesDialogViewModel => create_pdf_courses::desenhar,
        CreateImageFilesDialogViewModel => create_image_files::desenhar,
        CreateOcadFilesDialogViewModel => create_ocad_files::desenhar,
        CreateGpxDialogViewModel => create_gpx::desenhar,
        CreateKmlFilesDialogViewModel => create_kml_files::desenhar,
        CreateLiveloxDialogViewModel => create_livelox::desenhar,
        CreateRouteGadgetDialogViewModel => create_route_gadget::desenhar,
        OverwritingFilesDialogViewModel => overwriting_files::desenhar,
        PdfConversionInProgressDialogViewModel => pdf_conversion_in_progress::desenhar,
        ChangePrinterDialogViewModel => change_printer::desenhar,
        AboutDialogViewModel => about::desenhar,
        LicenseDialogViewModel => license::desenhar,
        SwitchLanguageDialogViewModel => switch_language::desenhar,
        UpdateAvailableDialogViewModel => update_available::desenhar,
        CrashDialogViewModel => crash::desenhar,
        ErrorDetailsDialogViewModel => error_details::desenhar,
    );
    None
}

/// `Util.IsCurrentCultureMetric()` for the culture of the program ([`crate::servicos::cultura`]): millimetres
/// everywhere but in the United States, Liberia and Myanmar.
pub fn metrico() -> bool {
    pp_core::util::is_current_culture_metric(&crate::servicos::cultura()).unwrap_or(false)
}

/// `MiscText.RequireStar`.
#[allow(non_snake_case)]
pub fn REQUER_ASTERISCO() -> &'static str {
    crate::t(
        "MiscText_RequireStar",
        "The customized text requires a \"*\" to indicate where the object being modified is placed.",
    )
}

/// A button at the right end of the row of the dialog (the row is as tall as the button, so the dialog does not grow).
pub fn botao_a_direita(ui: &mut Ui, texto: &str, estilo: EstiloBotao) -> bool {
    let largura = pp_ui::controlos::tamanho_botao(ui, texto, estilo).x;
    ui.horizontal(|ui| {
        ui.add_space((ui.available_width() - largura - ui.spacing().item_spacing.x).max(0.0));
        botao(ui, texto, estilo).clicked()
    })
    .inner
}

/// [`grupo`] that fills the width of its column (the groups of the printing and export dialogs, which sit side by side).
pub fn grupo_cheio<R>(ui: &mut Ui, titulo: &str, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong(titulo);
        ui.add_space(4.0);
        conteudo(ui)
    })
    .inner
}

/// A multi-line text box with the frame of a text field and its own scroll bars (`TextBox` with `AcceptsReturn`): `texto`
/// is the buffer (a `&mut &str` gives a read-only box whose text can still be selected and copied), `quebrar` wraps
/// the lines (else a horizontal scroll bar), `monoespacado` uses the fixed-pitch font. Its frame is annotated as
/// `campo:<sal>`.
pub fn caixa_texto(
    ui: &mut Ui,
    sal: &str,
    texto: &mut dyn egui::TextBuffer,
    tamanho: egui::Vec2,
    quebrar: bool,
    monoespacado: bool,
    dica: &str,
) -> egui::Response {
    use pp_ui::controlos::{Estado as EstadoControlo, anotar, chave_campo, pintar_campo};
    let cores = *pp_ui::Cores::do_ui(ui);
    let (rect, _) = ui.allocate_exact_size(tamanho, egui::Sense::hover());
    pintar_campo(ui.painter(), rect, EstadoControlo::Normal, false, false, &cores);
    anotar(ui, &chave_campo(sal), rect);
    let interior = rect.shrink(2.0);
    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(interior));
    egui::ScrollArea::both()
        .id_salt(sal)
        .auto_shrink(false)
        .show(&mut filho, |ui| {
            let mut edicao = egui::TextEdit::multiline(texto)
                .id(ui.scope_id().with(("caixa", sal)))
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::same(6)))
                .hint_text(RichText::new(dica).color(cores.placeholder))
                .min_size(interior.size())
                .desired_width(if quebrar { interior.width() - 14.0 } else { f32::INFINITY });
            if monoespacado {
                edicao = edicao.font(egui::TextStyle::Monospace);
            }
            ui.add(edicao)
        })
        .inner
}
