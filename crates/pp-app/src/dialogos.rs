//! The dialog service of the egui interface (batch 5.5a): `IDialogService` and the `ViewLocator` of C#.
//!
//! [`ServicoDialogos`] implements [`DialogService`]. `show_dialog` is called on the worker thread of the main
//! window ([`crate::nucleo`]) or on the helper thread of the initial screen, never on the thread of the interface:
//! the view model (`&mut dyn Any`, which cannot cross threads) is cloned into a box through the registry of the
//! known dialog types ([`tirar`]), queued, and the caller waits; the interface ([`AnfitriaoDialogos`]) draws it as a
//! modal window, and when it closes sends the box back, which is written over the caller's view model ([`repor`]).
//! The owned dialogs (`ShowOwnedDialog`: the progress window, "set print area", "move all controls") are shared
//! through their `Arc<Mutex<..>>` and drawn as non-modal windows; their handle is polled.
//!
//! The views: the message box, the file choosers (open and save, an egui chooser: no new crate), the course
//! selector inside the printing and PDF dialogs, the 19 dialogs of batch 5.5b (course and control dialogs), the 14 of
//! batch 5.5c (event, map, descriptions and symbols, with the 9 pages of the wizard), the 13 of batch 5.5d (printing,
//! preview, PDF and export files), the reports of batch 5.5e and the 6 of batch 5.5f (About, License, Switch Language,
//! Update Available, Crash and Error Details; all in [`crate::janelas`]) are real; a dialog whose view model has no
//! view there (none is left that a command or the controller opens) is a provisional window with its name, OK and
//! Cancel, which answers with the view model unchanged.
//! A view never locks the controller (a dialog opened by the controller runs with the lock held): the modal dialogs
//! that need it run a copy of their view model on a helper thread ([`janelas::lancar`]), and the owned dialogs whose
//! view model is shared with the controller ("set print area") ask the worker thread of the main window
//! ([`AnfitriaoDialogos::tarefas`]), which runs their tasks in order with the other inputs of the window.

use crate::janelas;
use crate::nucleo::{Repintar, bloquear};
use crate::seletor_ficheiros::SeletorFicheiros;
use egui::{Align, Context, Id, Key, Layout, RichText, Ui};
use pp_app_core::dialogs::*;
use pp_core::services::{DialogService, NonModalDialog};
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread::ThreadId;

/// The short name of a view model type: "AddCourseDialogViewModel" for `pp_app_core::dialogs::AddCourseDialogViewModel`.
fn nome_curto<T>() -> &'static str {
    let completo = std::any::type_name::<T>();
    completo.rsplit("::").next().unwrap_or(completo)
}

macro_rules! registo {
    ($($t:ty),* $(,)?; $($m:ty),* $(,)?) => {
        /// Copies a known dialog view model into a box that can cross threads, with the name of its type (the
        /// `ViewLocator` of C# finds the view by this type): a clone, or for the view models that cannot be cloned
        /// the view model itself, moved out (the caller waits, and gets it back with [`repor`]); `None` for an
        /// unknown type.
        pub fn tirar(vm: &mut dyn Any) -> Option<(&'static str, Box<dyn Any + Send>)> {
            $(
                if let Some(v) = vm.downcast_ref::<$t>() {
                    return Some((nome_curto::<$t>(), Box::new(v.clone())));
                }
            )*
            $(
                if let Some(v) = vm.downcast_mut::<$m>() {
                    return Some((nome_curto::<$m>(), Box::new(std::mem::take(v))));
                }
            )*
            None
        }

        /// Writes a box given back by the interface over the caller's view model (the same type).
        pub fn repor(vm: &mut dyn Any, caixa: Box<dyn Any + Send>) {
            $(
                if let Some(destino) = vm.downcast_mut::<$t>() {
                    if let Ok(origem) = caixa.downcast::<$t>() {
                        *destino = *origem;
                    }
                    return;
                }
            )*
            $(
                if let Some(destino) = vm.downcast_mut::<$m>() {
                    if let Ok(origem) = caixa.downcast::<$m>() {
                        *destino = *origem;
                    }
                    return;
                }
            )*
        }

        /// The names of every registered type (for the tests).
        pub const TIPOS: &[&str] = &[$(stringify!($t)),*, $(stringify!($m)),*];
    };
}

registo!(
    MessageBoxDialogViewModel,
    ColorChooserDialogViewModel,
    MoveControlChoiceDialogViewModel,
    OperationInProgressDialogViewModel,
    FileOpenSingleViewModel,
    FileSaveViewModel,
    NonPrintableObjectsDialogViewModel,
    MissingFontsDialogViewModel,
    ViewAdditionalCoursesDialogViewModel,
    MapIssueChoiceDialogViewModel,
    ChangeSpecialCoursesDialogViewModel,
    AutoNumberingDialogViewModel,
    UnusedControlsDialogViewModel,
    MoveAllControlsDialogViewModel,
    OverwritingFilesDialogViewModel,
    ReportDialogViewModel,
    AboutDialogViewModel,
    LicenseDialogViewModel,
    CrashDialogViewModel,
    ErrorDetailsDialogViewModel,
    CoursePartPropertiesDialogViewModel,
    AddCourseDialogViewModel,
    AddTextLineDialogViewModel,
    AddVariationDialogViewModel,
    AllControlsPropertiesDialogViewModel,
    ChangeAllCodesDialogViewModel,
    ChangeCourseOrderDialogViewModel,
    CourseAppearanceDialogViewModel,
    ChangePrinterDialogViewModel,
    CourseLoadDialogViewModel,
    CreateGpxDialogViewModel,
    CreateImageFilesDialogViewModel,
    CreateKmlFilesDialogViewModel,
    CreateOcadFilesDialogViewModel,
    CreatePdfCoursesDialogViewModel,
    CreateLiveloxDialogViewModel,
    CreateRouteGadgetDialogViewModel,
    CustomSymbolTextDialogViewModel,
    EnterSymbolTextDialogViewModel,
    EventFileDialogViewModel,
    InitialScreenViewModel,
    LegAssignmentsDialogViewModel,
    LinePropertiesDialogViewModel,
    NewEventWizardViewModel,
    PageSetupDialogViewModel,
    PrintCoursesDialogViewModel,
    PrintDescriptionsDialogViewModel,

    PrintPunchesDialogViewModel,
    PunchCardLayoutDialogViewModel,
    PunchPatternDialogViewModel,
    SelectLocationsForMoveDialogViewModel,
    SelectVariationsDialogViewModel,
    SetPrintAreaDialogViewModel,
    SwitchLanguageDialogViewModel,
    TeamVariationsDialogViewModel,
    TextPropertiesDialogViewModel,
    UpdateAvailableDialogViewModel;
    PrintPreviewDialogViewModel,
);

/// A modal dialog waiting for the interface.
pub struct Pedido {
    /// A number for the egui ids.
    pub id: u64,
    /// The name of the view model type.
    pub nome: &'static str,
    /// The copy of the view model, edited by the interface.
    pub vm: Box<dyn Any + Send>,
    resposta: Sender<(bool, Box<dyn Any + Send>)>,
}

/// The state of an owned dialog, shared by its handle and the interface.
#[derive(Default)]
struct EstadoDono {
    fechado: AtomicBool,
    programatico: AtomicBool,
    resultado: AtomicBool,
}

/// An owned (non-modal) dialog shown by the interface.
pub struct NaoModal {
    /// A number for the egui ids.
    pub id: u64,
    /// The view model, shared with the caller.
    pub vm: Arc<Mutex<dyn Any + Send>>,
    /// The owner is disabled while it is open (`disableOwner`).
    pub desativar_dono: bool,
    estado: Arc<EstadoDono>,
}

/// The handle of an owned dialog ([`NonModalDialog`]).
struct Pega {
    vm: Arc<Mutex<dyn Any + Send>>,
    estado: Arc<EstadoDono>,
    repintar: Option<Repintar>,
}

impl NonModalDialog for Pega {
    fn view_model(&self) -> Arc<Mutex<dyn Any + Send>> {
        Arc::clone(&self.vm)
    }

    fn is_closed(&self) -> bool {
        self.estado.fechado.load(Ordering::SeqCst)
    }

    fn closed_programmatically(&self) -> bool {
        self.estado.programatico.load(Ordering::SeqCst)
    }

    fn result(&self) -> bool {
        self.estado.resultado.load(Ordering::SeqCst)
    }

    fn close(&mut self) {
        if !self.estado.fechado.swap(true, Ordering::SeqCst) {
            self.estado.programatico.store(true, Ordering::SeqCst);
            if let Some(repintar) = &self.repintar {
                repintar();
            }
        }
    }
}

/// The dialog service ([`DialogService`]), shared by the worker threads and the interface.
pub struct ServicoDialogos {
    pedidos: Mutex<Vec<Pedido>>,
    nao_modais: Mutex<Vec<NaoModal>>,
    repintar: Mutex<Option<Repintar>>,
    fio_interface: ThreadId,
    proximo: AtomicU64,
    /// The answers of the next dialogs, for the tests without interface: (type name, answer, edit).
    respostas_automaticas: Mutex<Vec<RespostaAutomatica>>,
    /// Every other dialog is cancelled at once, as without a dialog service (tests).
    cancelar_restantes: AtomicBool,
}

/// The change of a view model before an automatic answer.
pub type Editar = Box<dyn FnOnce(&mut dyn Any) + Send>;

/// An answer given without interface (tests and measurements): the dialog of a type is answered with `ok` after
/// `editar` changed its view model.
pub struct RespostaAutomatica {
    /// The name of the view model type.
    pub nome: &'static str,
    /// OK or Cancel.
    pub ok: bool,
    /// Changes the view model before the answer.
    pub editar: Editar,
}

impl ServicoDialogos {
    /// A service whose interface runs on the current thread.
    pub fn new() -> ServicoDialogos {
        ServicoDialogos {
            pedidos: Mutex::new(Vec::new()),
            nao_modais: Mutex::new(Vec::new()),
            repintar: Mutex::new(None),
            fio_interface: std::thread::current().id(),
            proximo: AtomicU64::new(1),
            respostas_automaticas: Mutex::new(Vec::new()),
            cancelar_restantes: AtomicBool::new(false),
        }
    }

    /// Sets the function that wakes the interface.
    pub fn definir_repintar(&self, repintar: Repintar) {
        *bloquear(&self.repintar) = Some(repintar);
    }

    /// Cancels at once every dialog without an automatic answer, as a controller without dialog service does
    /// (tests).
    pub fn cancelar_restantes(&self, sim: bool) {
        self.cancelar_restantes.store(sim, Ordering::SeqCst);
    }

    /// The automatic answers not used yet (tests).
    pub fn respostas_por_usar(&self) -> usize {
        bloquear(&self.respostas_automaticas).len()
    }

    /// Queues an answer given without interface (tests).
    pub fn responder_automaticamente(&self, resposta: RespostaAutomatica) {
        bloquear(&self.respostas_automaticas).push(resposta);
    }

    pub(crate) fn acordar(&self) {
        if let Some(repintar) = bloquear(&self.repintar).as_ref() {
            repintar();
        }
    }

    /// A modal dialog is waiting.
    pub fn ha_pedido(&self) -> bool {
        !bloquear(&self.pedidos).is_empty()
    }

    /// A modal dialog drawn by the program is waiting (the file dialogs are windows of the system).
    pub fn ha_pedido_desenhado(&self) -> bool {
        bloquear(&self.pedidos).iter().any(|p| !matches!(p.nome, "FileOpenSingleViewModel" | "FileSaveViewModel"))
    }

    /// The names of the waiting modal dialogs (tests).
    pub fn nomes_pendentes(&self) -> Vec<&'static str> {
        bloquear(&self.pedidos).iter().map(|p| p.nome).collect()
    }
    /// An open owned dialog disables its owner.
    /// The view models of the owned dialogs that are open (for the tests).
    pub fn vms_nao_modais(&self) -> Vec<Arc<Mutex<dyn Any + Send>>> {
        bloquear(&self.nao_modais)
            .iter()
            .filter(|d| !d.estado.fechado.load(Ordering::SeqCst))
            .map(|d| Arc::clone(&d.vm))
            .collect()
    }

    /// An open owned dialog disables its owner.
    pub fn dono_desativado(&self) -> bool {
        bloquear(&self.nao_modais).iter().any(|d| d.desativar_dono)
    }

    /// Answers the last waiting modal dialog (the interface, or a test).
    pub fn responder(&self, ok: bool) {
        let pedido = bloquear(&self.pedidos).pop();
        if let Some(p) = pedido {
            let _ = p.resposta.send((ok, p.vm));
        }
    }
}

impl Default for ServicoDialogos {
    fn default() -> Self {
        ServicoDialogos::new()
    }
}

impl DialogService for ServicoDialogos {
    fn show_dialog(&self, view_model: &mut dyn Any) -> bool {
        let Some((nome, mut caixa)) = tirar(view_model) else {
            eprintln!("Purple Pen: no view for this dialog");
            return false;
        };
        let automatica = {
            let mut fila = bloquear(&self.respostas_automaticas);
            fila.iter().position(|r| r.nome == nome).map(|i| fila.remove(i))
        };
        if let Some(resposta) = automatica {
            (resposta.editar)(caixa.as_mut());
            repor(view_model, caixa);
            return resposta.ok;
        }
        if self.cancelar_restantes.load(Ordering::SeqCst) {
            return false;
        }
        if std::thread::current().id() == self.fio_interface {
            // The interface would wait for itself: a programming error of the application (see the module).
            eprintln!("Purple Pen: the dialog {nome} was opened on the thread of the interface and is cancelled");
            return false;
        }
        let (envio, rececao) = channel();
        let id = self.proximo.fetch_add(1, Ordering::SeqCst);
        bloquear(&self.pedidos).push(Pedido { id, nome, vm: caixa, resposta: envio });
        self.acordar();
        match rececao.recv() {
            Ok((ok, devolvido)) => {
                repor(view_model, devolvido);
                ok
            }
            Err(_) => false,
        }
    }

    fn show_owned_dialog(
        &self,
        view_model: Arc<Mutex<dyn Any + Send>>,
        disable_owner: bool,
    ) -> Box<dyn NonModalDialog> {
        let estado = Arc::new(EstadoDono::default());
        let id = self.proximo.fetch_add(1, Ordering::SeqCst);
        bloquear(&self.nao_modais).push(NaoModal {
            id,
            vm: Arc::clone(&view_model),
            desativar_dono: disable_owner,
            estado: Arc::clone(&estado),
        });
        self.acordar();
        Box::new(Pega { vm: view_model, estado, repintar: bloquear(&self.repintar).clone() })
    }
}

/// The state of the interface of one dialog, kept between frames.
enum EstadoUi {
    Ficheiro(Box<SeletorFicheiros>),
    Janela(Box<janelas::Estado>),
}

/// The interface side of the dialogs: draws the waiting modal dialog and the owned dialogs.
#[derive(Default)]
pub struct AnfitriaoDialogos {
    estados: HashMap<u64, EstadoUi>,
    estados_nao_modais: HashMap<u64, EstadoUi>,
    /// An owned dialog was closed by the user in the last frame (the main window polls it at idle time).
    pub fechou_nao_modal: bool,
    /// The tasks that the owned dialogs asked for the worker thread of the main window, in order (the application
    /// sends them with [`crate::nucleo::Nucleo::enviar`] after each frame).
    pub tarefas: Vec<crate::nucleo::Tarefa>,
    /// The copy of the view model of each owned dialog in its last frame, with its name (see `desenhar_nao_modais`).
    copias_nao_modais: HashMap<u64, (&'static str, Box<dyn Any + Send>)>,
    /// The number of owned dialogs drawn in the last frame, their copy included (for the tests).
    pub nao_modais_desenhados: usize,
}

/// The space kept free around a dialog, inside the main window, logical pixels.
const MARGEM_DIALOGO: f32 = 8.0;

/// The width of the text of a message box, logical pixels, when the window is wide enough.
const LARGURA_MENSAGEM: f32 = 460.0;

/// The text of the OK button (`OKButton`).
#[allow(non_snake_case)]
fn OK() -> &'static str {
    crate::t("OKButton", "OK")
}

/// The text of the Cancel button (`CancelButton`).
#[allow(non_snake_case)]
fn CANCELAR() -> &'static str {
    crate::t("CancelButton", "Cancel")
}

/// The text of a key ([`crate::t`]) without its access key marker: "_Next >" gives "Next >".
pub fn sem_tecla(chave: &str, ingles: &'static str) -> String {
    pp_app_core::main_window_commands::remove_access_key_marker(Some(crate::t(chave, ingles)))
}

impl AnfitriaoDialogos {
    /// Draws the dialogs of the service; true when a modal dialog is open (the main window is then disabled).
    pub fn desenhar(&mut self, ctx: &Context, servico: &Arc<ServicoDialogos>, pai: Option<&eframe::Frame>) -> bool {
        self.desenhar_nao_modais(ctx, servico);
        let mut pedidos = bloquear(&servico.pedidos);
        let Some(pedido) = pedidos.last_mut() else {
            self.estados.retain(|_, _| false);
            return false;
        };
        let id = pedido.id;
        let nome = pedido.nome;
        let estado = self.estados.entry(id).or_insert_with(|| novo_estado(pedido));
        let mut fim: Option<bool> = None;
        // The dialog is never larger than the window: its content scrolls (texts wrap to its width), and when it
        // scrolls the footer (help, OK, Cancel) stays fixed at the bottom of the dialog (see `janelas::rodape_extra`).
        let id_modal = Id::unique(("pp-dialogo", id));
        let id_fixo = id_modal.with("rodape-fixo");
        let id_rolar = id_modal.with("rolar");
        let anterior: Option<egui::Rect> = ctx.data(|d| d.get_temp(id_fixo));
        // `Some((x, y))`: the dialog did not fit in the window (in width, in height) and is drawn scrolling.
        let rolar: Option<(bool, bool)> = ctx.data(|d| d.get_temp(id_rolar));
        let limite = ctx.content_rect().shrink(MARGEM_DIALOGO);
        // The frame of the modal takes some room around the content.
        let quadro = 2.0 * 12.0;
        let modal = egui::Modal::new(id_modal).show(ctx, |ui| {
            let Some((rolar_x, rolar_y)) = rolar else {
                // It fits: drawn as it is.
                fim = desenhar_vista(ui, nome, pedido.vm.as_mut(), estado, servico, pai);
                return;
            };
            let reserva = if anterior.is_some() { janelas::ALTURA_RODAPE } else { 0.0 };
            let (largura, altura) = (limite.width() - quadro, limite.height() - quadro - reserva);
            // Sideways only when the content really is wider than the window (a few pixels of frame do not count).
            let mut rolagem = egui::ScrollArea::new([rolar_x, true])
                .id_salt("pp-dialogo-rolagem")
                .max_width(largura)
                .max_height(altura)
                .auto_shrink([true, true]);
            // On the side that does not fit, the dialog takes all the room of the window.
            if rolar_x {
                rolagem = rolagem.min_scrolled_width(largura);
            }
            if rolar_y {
                rolagem = rolagem.min_scrolled_height(altura);
            }
            let area = rolagem.show(ui, |ui| {
                ui.set_max_width(largura);
                janelas::definir_rodape_fixo(ui.ctx(), anterior);
                let r = desenhar_vista(ui, nome, pedido.vm.as_mut(), estado, servico, pai);
                janelas::definir_rodape_fixo(ui.ctx(), None);
                r
            });
            fim = area.inner;
            if anterior.is_some() {
                ui.add_space(janelas::ALTURA_RODAPE);
            }
            // The footer goes at the bottom of the dialog, over the room kept for it, from the next frame on.
            let rect = ui.min_rect();
            let fixo = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.bottom() - janelas::ALTURA_RODAPE),
                rect.right_bottom(),
            );
            let largo = area.content_size.x > largura + 2.0;
            let cabe = area.content_size.x <= largura + 1.0
                && area.content_size.y + janelas::ALTURA_RODAPE <= limite.height() - quadro + 1.0;
            ui.ctx().data_mut(|d| {
                if cabe {
                    // It fits again (the window grew): back to the plain drawing.
                    d.remove::<(bool, bool)>(id_rolar);
                    d.remove::<egui::Rect>(id_fixo);
                } else {
                    d.insert_temp(id_fixo, fixo);
                    if largo != rolar_x {
                        d.insert_temp(id_rolar, (largo, rolar_y));
                    }
                }
            });
            // The footer goes to its place in the next frame, which must not wait for an input of the user (outside
            // `data_mut`: the context is locked inside it).
            let mudou = anterior.is_none_or(|a| a.min.distance(fixo.min) > 0.5);
            if !cabe && (largo != rolar_x || mudou) {
                ui.ctx().request_repaint();
            }
        });
        if rolar.is_none() {
            let r = modal.response.rect;
            let (x, y) = (r.width() > limite.width() + 1.0, r.height() > limite.height() + 1.0);
            if x || y {
                ctx.data_mut(|d| d.insert_temp(id_rolar, (x, y)));
                ctx.request_repaint();
            }
        }
        let ocupado = matches!(estado, EstadoUi::Janela(j) if j.ocupado());
        // `should_close` without the click on the backdrop (batch 5.7-2a): a click outside the dialog does nothing, as
        // on the owner window of a modal dialog of C#; Esc (when no popup is open) cancels a dialog whose view does
        // not answer it.
        if fim.is_none() && nome != "MessageBoxDialogViewModel" && !ocupado {
            let esc = || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
            if modal.response.should_close() || (modal.is_top_modal && !modal.any_popup_open && esc()) {
                fim = Some(false);
            }
        }
        if let Some(ok) = fim {
            let p = pedidos.pop();
            drop(pedidos);
            self.estados.remove(&id);
            if let Some(p) = p {
                let _ = p.resposta.send((ok, p.vm));
            }
        }
        true
    }

    fn desenhar_nao_modais(&mut self, ctx: &Context, servico: &Arc<ServicoDialogos>) {
        self.fechou_nao_modal = false;
        self.nao_modais_desenhados = 0;
        let mut lista = bloquear(&servico.nao_modais);
        lista.retain(|d| !d.estado.fechado.load(Ordering::SeqCst));
        for d in lista.iter() {
            let mut vm = match d.vm.try_lock() {
                Ok(vm) => vm,
                // A view model left poisoned by a panic is free (batch 5.7-2a).
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    // The worker or the controller holds the view model in this frame (batch 5.7-2a, M1): the copy
                    // of the last frame is drawn, disabled, in the same window, so that the window does not flicker
                    // and a click there does not reach the map under it. The copy has a state of its own: it starts
                    // nothing and asks the worker for nothing.
                    if let Some((nome, copia)) = self.copias_nao_modais.get_mut(&d.id) {
                        let nome = *nome;
                        let mut estado = EstadoUi::Janela(Box::new(janelas::Estado {
                            iniciado: true,
                            ..janelas::Estado::default()
                        }));
                        egui::Window::new(titulo_nao_modal(nome))
                            .id(Id::unique(("pp-dono", d.id)))
                            .collapsible(nome == "SetPrintAreaDialogViewModel")
                            .resizable(false)
                            .show(ctx, |ui| {
                                ui.disable();
                                let _ = desenhar_vista(ui, nome, copia.as_mut(), &mut estado, servico, None);
                            });
                        self.nao_modais_desenhados += 1;
                    }
                    continue;
                }
            };
            let nome = nome_nao_modal(&*vm);
            let mut fim: Option<bool> = None;
            let estado = self.estados_nao_modais.entry(d.id).or_insert_with(|| {
                EstadoUi::Janela(Box::new(janelas::Estado {
                    partilhado: Some(Arc::clone(&d.vm)),
                    ..janelas::Estado::default()
                }))
            });
            let limite_nao_modal = ctx.content_rect().shrink(MARGEM_DIALOGO);
            // The windows that work on the map while they are open (the print area is dragged on the map) start in
            // the lower right corner, away from the middle of the map, and can be folded to their title bar.
            let sobre_mapa = nome == "SetPrintAreaDialogViewModel";
            let mut janela = egui::Window::new(titulo_nao_modal(nome))
                .id(Id::unique(("pp-dono", d.id)))
                .collapsible(sobre_mapa)
                .resizable(false)
                // On small screens the window keeps inside the screen and scrolls instead of being cut.
                .max_height(limite_nao_modal.height())
                .constrain_to(limite_nao_modal)
                .scroll([false, true]);
            if sobre_mapa {
                janela = janela.pivot(egui::Align2::RIGHT_BOTTOM).default_pos(limite_nao_modal.right_bottom());
            }
            janela.show(ctx, |ui| fim = desenhar_vista(ui, nome, &mut *vm as &mut dyn Any, estado, servico, None));
            self.nao_modais_desenhados += 1;
            if let EstadoUi::Janela(j) = estado {
                self.tarefas.append(&mut j.trabalho);
            }
            if let Some(copia) = copiar_nao_modal(&*vm) {
                self.copias_nao_modais.insert(d.id, (nome, copia));
            }
            if let Some(ok) = fim {
                d.estado.resultado.store(ok, Ordering::SeqCst);
                d.estado.fechado.store(true, Ordering::SeqCst);
                self.fechou_nao_modal = true;
            }
        }
        self.estados_nao_modais.retain(|id, _| lista.iter().any(|d| d.id == *id));
        self.copias_nao_modais.retain(|id, _| lista.iter().any(|d| d.id == *id));
    }
}

/// A copy of the view model of an owned dialog, drawn while the view model is held (see `desenhar_nao_modais`).
fn copiar_nao_modal(vm: &(dyn Any + Send)) -> Option<Box<dyn Any + Send>> {
    let vm: &dyn Any = vm;
    if let Some(v) = vm.downcast_ref::<OperationInProgressDialogViewModel>() {
        return Some(Box::new(v.clone()));
    }
    if let Some(v) = vm.downcast_ref::<SetPrintAreaDialogViewModel>() {
        return Some(Box::new(v.clone()));
    }
    if let Some(v) = vm.downcast_ref::<SelectLocationsForMoveDialogViewModel>() {
        return Some(Box::new(v.clone()));
    }
    if let Some(v) = vm.downcast_ref::<PdfConversionInProgressDialogViewModel>() {
        return Some(Box::new(v.clone()));
    }
    None
}

/// The name of the view model of an owned dialog.
fn nome_nao_modal(vm: &(dyn Any + Send)) -> &'static str {
    let vm: &dyn Any = vm;
    if vm.is::<OperationInProgressDialogViewModel>() {
        "OperationInProgressDialogViewModel"
    } else if vm.is::<SetPrintAreaDialogViewModel>() {
        "SetPrintAreaDialogViewModel"
    } else if vm.is::<SelectLocationsForMoveDialogViewModel>() {
        "SelectLocationsForMoveDialogViewModel"
    } else if vm.is::<PdfConversionInProgressDialogViewModel>() {
        "PdfConversionInProgressDialogViewModel"
    } else {
        "Dialog"
    }
}

fn novo_estado(pedido: &mut Pedido) -> EstadoUi {
    let vm: &mut dyn Any = pedido.vm.as_mut();
    if let Some(f) = vm.downcast_ref::<FileOpenSingleViewModel>() {
        return EstadoUi::Ficheiro(Box::new(SeletorFicheiros::abrir(&f.file_filters, f.initial_file_filter_index)));
    }
    if let Some(f) = vm.downcast_ref::<FileSaveViewModel>() {
        return EstadoUi::Ficheiro(Box::new(SeletorFicheiros::gravar(f)));
    }
    EstadoUi::Janela(Box::default())
}

/// The title of a dialog without its own view: "AddCourseDialogViewModel" gives "Add Course Dialog".
pub fn titulo_provisorio(nome: &str) -> String {
    let base = nome.strip_suffix("ViewModel").unwrap_or(nome);
    let mut titulo = String::new();
    for (i, c) in base.chars().enumerate() {
        if i > 0 && c.is_uppercase() {
            titulo.push(' ');
        }
        titulo.push(c);
    }
    titulo
}

/// Draws the view of a dialog; `Some(ok)` when it closes.
fn desenhar_vista(
    ui: &mut Ui,
    nome: &str,
    vm: &mut dyn Any,
    estado: &mut EstadoUi,
    servico: &Arc<ServicoDialogos>,
    pai: Option<&eframe::Frame>,
) -> Option<bool> {
    if let Some(m) = vm.downcast_mut::<MessageBoxDialogViewModel>() {
        return caixa_mensagem(ui, m);
    }
    if let Some(p) = vm.downcast_mut::<OperationInProgressDialogViewModel>() {
        return progresso(ui, p);
    }
    match estado {
        EstadoUi::Ficheiro(seletor) => {
            let fim = seletor.desenhar(ui, pai)?;
            let escolhido = fim.then(|| seletor.escolhido()).flatten();
            if let Some(f) = vm.downcast_mut::<FileOpenSingleViewModel>() {
                f.selected_file = escolhido.clone();
            } else if let Some(f) = vm.downcast_mut::<FileSaveViewModel>() {
                f.selected_file = escolhido.clone();
                f.file_filter_index = seletor.filtro_escolhido();
            }
            Some(fim && escolhido.is_some())
        }
        EstadoUi::Janela(janela) => {
            janela.pasta.usar_sistema(pai.is_some());
            let fim = janelas::desenhar(ui, vm, janela, servico);
            janela.pasta.abrir_sistema(ui.ctx(), pai);
            match fim {
                Some(fim) => fim,
                None => provisorio(ui, nome),
            }
        }
    }
}

/// The provisional window of a dialog whose view model has no egui view (see the module): its name, a note, OK
/// and Cancel.
fn provisorio(ui: &mut Ui, nome: &str) -> Option<bool> {
    ui.set_min_width(320.0);
    ui.heading(titulo_provisorio(nome));
    ui.add_space(4.0);
    ui.label(RichText::new(format!("{nome}: provisional window (batch 5.5a).")).weak());
    ui.add_space(8.0);
    botoes_ok_cancelar(ui)
}

/// OK and Cancel on the right, Enter and Esc.
pub fn botoes_ok_cancelar(ui: &mut Ui) -> Option<bool> {
    let mut fim = None;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if pp_ui::controlos::botao(ui, CANCELAR(), pp_ui::controlos::EstiloBotao::Normal).clicked() {
            fim = Some(false);
        }
        if pp_ui::controlos::botao(ui, OK(), pp_ui::controlos::EstiloBotao::Primario).clicked() {
            fim = Some(true);
        }
    });
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Escape)) {
        fim = Some(false);
    }
    fim
}

/// The message box (`MessageBoxDialog`): icon, message and the buttons of its kind; Enter chooses the default
/// button, Esc chooses Cancel (or No, or OK for a box with only OK).
fn caixa_mensagem(ui: &mut Ui, m: &mut MessageBoxDialogViewModel) -> Option<bool> {
    use pp_ui::icones::Icone;
    ui.set_max_width(janelas::largura_disponivel(ui).min(LARGURA_MENSAGEM));
    let titulo = RichText::new(m.title.clone().unwrap_or_else(|| "Purple Pen".to_string())).strong();
    ui.add(egui::Label::new(titulo).wrap());
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        let icone = match m.icon {
            MessageBoxIcon::Information => Some(Icone::Informacao),
            MessageBoxIcon::Warning => Some(Icone::Aviso),
            MessageBoxIcon::Error => Some(Icone::Erro),
            MessageBoxIcon::Question => Some(Icone::Pergunta),
            MessageBoxIcon::None => None,
        };
        if let Some(icone) = icone {
            pp_ui::icones::mostrar(ui, icone, 32.0, true);
        }
        // A horizontal layout does not wrap its texts by itself: the dialog would grow out of the window.
        ui.add(egui::Label::new(m.message.replace("\r\n", "\n")).wrap());
    });
    ui.add_space(10.0);
    let ok = (MessageBoxButton::Ok, OK());
    let cancelar = (MessageBoxButton::Cancel, CANCELAR());
    let sim = (MessageBoxButton::Yes, crate::t("YesButton", "Yes"));
    let nao = (MessageBoxButton::No, crate::t("NoButton", "No"));
    let botoes = match m.buttons {
        MessageBoxButtons::Ok => vec![ok],
        MessageBoxButtons::OkCancel => vec![ok, cancelar],
        MessageBoxButtons::YesNo => vec![sim, nao],
        MessageBoxButtons::YesNoCancel => vec![sim, nao, cancelar],
    };
    let mut escolhido = None;
    // When the message is taller than the window it scrolls, with the buttons fixed at the bottom of the dialog.
    janelas::rodape_livre(ui, |ui| {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (botao, texto) in botoes.iter().rev() {
                    let estilo = if *botao == m.default_button {
                        pp_ui::controlos::EstiloBotao::Primario
                    } else {
                        pp_ui::controlos::EstiloBotao::Normal
                    };
                    if pp_ui::controlos::botao(ui, texto, estilo).clicked() {
                        escolhido = Some(*botao);
                    }
                }
            });
        });
    });
    if escolhido.is_none() {
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            escolhido = Some(m.default_button);
        } else if ui.input(|i| i.key_pressed(Key::Escape)) {
            escolhido = match m.buttons {
                MessageBoxButtons::Ok => Some(MessageBoxButton::Ok),
                MessageBoxButtons::OkCancel | MessageBoxButtons::YesNoCancel => Some(MessageBoxButton::Cancel),
                // Without Cancel, No answers Esc (`MessageBoxDialog.axaml.cs`, batch 5.7-2a).
                MessageBoxButtons::YesNo => Some(MessageBoxButton::No),
            };
        }
    }
    let botao = escolhido?;
    m.chosen_button = botao;
    Some(matches!(botao, MessageBoxButton::Ok | MessageBoxButton::Yes))
}

/// The progress window of a long operation (`OperationInProgressDialog`): the text, the bar and Cancel.
fn progresso(ui: &mut Ui, p: &mut OperationInProgressDialogViewModel) -> Option<bool> {
    ui.set_min_width(360.0);
    // The operation runs on the worker and changes the view model without waking the interface (batch 5.6).
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    ui.label(&p.information_label);
    match p.progress_amount {
        Some(f) => ui.add(egui::ProgressBar::new(f as f32)),
        None => ui.add(egui::ProgressBar::new(0.0).animate(true)),
    };
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        pp_ui::controlos::botao(ui, CANCELAR(), pp_ui::controlos::EstiloBotao::Normal).clicked().then_some(false)
    })
    .inner
}

/// The title of the window of an owned dialog: the view model name for the ones that have no title of their own.
fn titulo_nao_modal(nome: &'static str) -> &'static str {
    match nome {
        "SetPrintAreaDialogViewModel" => crate::t("SetPrintAreaDialog_Text", "Set Print Area"),
        "PdfConversionInProgressDialogViewModel" => crate::t("PdfConversionInProgress_Text", "Reading PDF"),
        "OperationInProgressDialogViewModel" => crate::t("OperationInProgress_Text", "Operation In Progress"),
        "SelectLocationsForMoveDialogViewModel" => crate::t("CommandNameText_MoveAllControls", "Move All Controls"),
        other => other,
    }
}
