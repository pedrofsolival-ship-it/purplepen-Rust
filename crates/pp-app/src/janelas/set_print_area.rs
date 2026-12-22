//! `SetPrintAreaDialogViewModel`: the owned window of "set print area" while the controller is in the mode that drags the
//! print rectangle. The view model is shared with the controller. The window never locks the controller: it writes the
//! fields of its view model at once (the binding of C#), and what the controller must do in answer (the update of the
//! print area after a change of a field, the poll of the rectangle every half second, Done and Cancel) is asked of the
//! worker thread of the main window ([`crate::nucleo`]) as tasks, in the order in which the user made the changes
//! ([`Estado::trabalho`]). Each task locks the controller and works on a copy of the view model taken when the user
//! acted; only the poll locks the shared view model afterwards, briefly, to turn `Automatic` off.

use super::{Estado, grupo, metrico};
use crate::dialogos::ServicoDialogos;
use crate::nucleo::{Tarefa, bloquear};
use egui::{Align, Layout, Ui};
use pp_app_core::dialogs::SetPrintAreaDialogViewModel;
use pp_app_core::{SharedController, lock_controller};
use pp_core::controller::Controller;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda, caixa_marcar};
use pp_ui::papel::{Papel, desenhar as papel};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// The fields of the window.
#[derive(Clone, Copy, PartialEq)]
struct Campos {
    automatico: bool,
    fixar: bool,
    largura: i32,
    altura: i32,
    margem: i32,
    paisagem: bool,
}

/// A change of a field made by the user.
#[derive(Clone, Copy)]
enum Mudanca {
    Automatico(bool),
    Fixar(bool),
    Largura(i32),
    Altura(i32),
    Margem(i32),
    Paisagem(bool),
}

impl Campos {
    fn do_vm(vm: &SetPrintAreaDialogViewModel) -> Campos {
        Campos {
            automatico: vm.automatic(),
            fixar: vm.fix_size_to_paper(),
            largura: vm.paper_width(),
            altura: vm.paper_height(),
            margem: vm.paper_margin(),
            paisagem: vm.landscape(),
        }
    }
}

/// What the window keeps between frames.
#[derive(Default)]
struct Local {
    /// The time of the last poll of the rectangle (`updateTimer`, 500 ms).
    ultimo_sondar: f64,
    /// The answers to changes of the fields that the worker has not run yet (no poll is asked meanwhile: the poll
    /// compares the rectangle of the controller with the automatic one of the fields, which the controller has not
    /// received yet).
    reacoes: Arc<AtomicUsize>,
    /// A poll of the rectangle is waiting for the worker.
    sondagem: Arc<AtomicBool>,
    /// Done (true) or Cancel (false) was pressed and sent to the worker.
    fim: Option<bool>,
}

/// Writes a change in the view model only (the `_with` setters with no controller do not touch it).
fn escrever(vm: &mut SetPrintAreaDialogViewModel, m: Mudanca) {
    match m {
        Mudanca::Automatico(v) => vm.set_automatic_with(v, None),
        Mudanca::Fixar(v) => vm.set_fix_size_to_paper_with(v, None),
        Mudanca::Largura(v) => vm.set_paper_width_with(v, None),
        Mudanca::Altura(v) => vm.set_paper_height_with(v, None),
        Mudanca::Margem(v) => vm.set_paper_margin_with(v, None),
        Mudanca::Paisagem(v) => vm.set_landscape_with(v, None),
    }
}

/// A task of the worker: locks the controller and runs `f` with it on `copia`, the copy of the view model taken when
/// the user acted (the fields as they were then, as the handlers of C# see them; the flags `finished` and
/// `window_closing` are shared with the view model of the window). The shared view model is not locked here, so the
/// window, which only tries to lock it in each frame, is never kept from being drawn by the worker.
fn tarefa(
    controlador: SharedController,
    mut copia: SetPrintAreaDialogViewModel,
    f: impl FnOnce(&mut SetPrintAreaDialogViewModel, &mut Controller) + Send + 'static,
) -> Tarefa {
    Box::new(move |_| {
        let mut c = lock_controller(&controlador);
        f(&mut copia, &mut c);
    })
}

/// The view; `Some(true)` when Done was run, `Some(false)` for Cancel. With Done, the controller ends the mode and
/// closes the window by itself (`Dispose`); with Cancel the window is closed here once the worker has cancelled the mode.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut SetPrintAreaDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    // The worker is reached only with a controller and the shared view model; without them nothing acts on a
    // controller and the window answers at once.
    let alvo = vm.controller.clone().zip(est.partilhado.clone());
    let agora = ui.input(|i| i.time);
    let local: &mut Local = est.local();
    let mut fim = local.fim;
    if let Some(ok) = fim
        && (vm.is_finished() || alvo.is_none())
    {
        return Some(ok);
    }
    let reacoes = Arc::clone(&local.reacoes);
    let sondagem = Arc::clone(&local.sondagem);
    let mut sondar = false;
    if agora - local.ultimo_sondar >= 0.5 {
        local.ultimo_sondar = agora;
        sondar = true;
    }
    let esperar = fim.is_some() || reacoes.load(Ordering::SeqCst) > 0 || sondagem.load(Ordering::SeqCst);
    ui.ctx().request_repaint_after(Duration::from_millis(if esperar { 30 } else { 500 }));

    let antes = Campos::do_vm(vm);
    let mut campos = antes;
    let mut premido = None;
    // Narrow, so that it hides as little of the map as it can.
    ui.set_min_width(300.0);
    // (the row of the buttons is laid out from the right and would otherwise widen the window to the screen)
    ui.set_max_width(380.0);
    // After Done or Cancel nothing more is asked: a change sent after `Confirm` would act outside the mode.
    ui.add_enabled_ui(fim.is_none(), |ui| {
        grupo(ui, crate::t("SetPrintAreaDialog_groupBoxPaperSize_Text", "Paper Size"), |ui| {
            papel(
                ui,
                "printArea",
                metrico(),
                &mut Papel {
                    largura: &mut campos.largura,
                    altura: &mut campos.altura,
                    margem: &mut campos.margem,
                    paisagem: &mut campos.paisagem,
                    margens: None,
                },
            );
        });
        ui.add_space(10.0);
        caixa_marcar(
            ui,
            &mut campos.automatico,
            crate::t("SetPrintAreaDialog_checkBoxAutomatic_Text", "Set Print Area Automatically"),
        );
        caixa_marcar(
            ui,
            &mut campos.fixar,
            crate::t("SetPrintAreaDialog_checkBoxFixSizeToPaper_Text", "Fix Print Area Size to Paper Size"),
        );
        ui.add_space(10.0);
        ui.add(
            egui::Label::new(crate::t(
                "SetPrintAreaDialog_setPrintAreaLabel_Text",
                "Set the desired printing area by dragging with the mouse.",
            ))
            .wrap(),
        );
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if botao_ajuda(ui).clicked() {
                crate::servicos::abrir_url("http://help.purple-pen.org/FileSetPrintArea.htm");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if botao(ui, crate::t("SetPrintAreaDialog_okButton_Text", "Done"), EstiloBotao::Primario).clicked() {
                    premido = Some(true);
                }
                if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                    premido = Some(false);
                }
            });
        });
    });

    // What the user changed in this frame, in the order of the fields.
    let mut mudancas = Vec::new();
    if campos.largura != antes.largura {
        mudancas.push(Mudanca::Largura(campos.largura));
    }
    if campos.altura != antes.altura {
        mudancas.push(Mudanca::Altura(campos.altura));
    }
    if campos.margem != antes.margem {
        mudancas.push(Mudanca::Margem(campos.margem));
    }
    if campos.paisagem != antes.paisagem {
        mudancas.push(Mudanca::Paisagem(campos.paisagem));
    }
    if campos.automatico != antes.automatico {
        mudancas.push(Mudanca::Automatico(campos.automatico));
    }
    if campos.fixar != antes.fixar {
        mudancas.push(Mudanca::Fixar(campos.fixar));
    }
    if premido.is_some() {
        fim = premido;
    }

    let Some((controlador, partilhado)) = alvo else {
        for m in mudancas {
            escrever(vm, m);
        }
        est.local::<Local>().fim = fim;
        return fim;
    };
    let mut tarefas: Vec<Tarefa> = Vec::new();
    // Each change is written in the view model, and the answer of the controller (`OnPaperWidthChanged` and the
    // others) goes to the worker with the copy of the fields right after it, as the handler of C# runs after each
    // property is set.
    for m in mudancas {
        escrever(vm, m);
        reacoes.fetch_add(1, Ordering::SeqCst);
        let reacoes = Arc::clone(&reacoes);
        tarefas.push(tarefa(Arc::clone(&controlador), vm.clone(), move |copia, c| {
            match m {
                Mudanca::Automatico(_) => copia.automatic_changed_with(Some(c)),
                _ => copia.print_area_changed_with(Some(c)),
            }
            reacoes.fetch_sub(1, Ordering::SeqCst);
        }));
    }
    // The poll of `UpdateTimer_Tick` (the rectangle was resized with the mouse, or dragged away from the automatic
    // one), one at a time and only when the controller has received every change. The new paper size of a resize is
    // written in the shared view model; when the rectangle was resized or moved, `Automatic` is turned off in the
    // shared view model (locked only for that, after the controller), unless the user changed a field meanwhile (a
    // change is written with the view model locked by the interface, and counted in `reacoes` in the same frame).
    if sondar && fim.is_none() && reacoes.load(Ordering::SeqCst) == 0 && !sondagem.swap(true, Ordering::SeqCst) {
        let reacoes = Arc::clone(&reacoes);
        let sondagem = Arc::clone(&sondagem);
        tarefas.push(tarefa(Arc::clone(&controlador), vm.clone(), move |copia, c| {
            if !copia.is_finished() && reacoes.load(Ordering::SeqCst) == 0 {
                let automatico = copia.automatic();
                let redimensionado = copia.apply_mouse_resize_with(Some(c));
                if !redimensionado && automatico {
                    copia.check_rectangle_moved_with(Some(c));
                }
                if redimensionado || automatico && !copia.automatic() {
                    let mut guarda = bloquear(&*partilhado);
                    if reacoes.load(Ordering::SeqCst) == 0
                        && let Some(vm) = guarda.downcast_mut::<SetPrintAreaDialogViewModel>()
                    {
                        // Only the fields: with no controller, the setters send nothing.
                        vm.set_automatic_with(false, None);
                        if redimensionado {
                            vm.set_paper_width_with(copia.paper_width(), None);
                            vm.set_paper_height_with(copia.paper_height(), None);
                            vm.set_landscape_with(copia.landscape(), None);
                        }
                    }
                }
            }
            sondagem.store(false, Ordering::SeqCst);
        }));
    }
    // Done (`Confirm`: the controller ends the mode and closes the window) or Cancel (`HandleClosing`: the mode is
    // cancelled; the window closes in the next frame, when the view model is finished), after the changes. The
    // buttons are disabled once one was pressed, so this is sent once.
    if let Some(ok) = premido {
        tarefas.push(tarefa(controlador, vm.clone(), move |copia, c| {
            if ok {
                copia.confirm_with(Some(c));
            } else {
                copia.handle_closing_with(Some(c));
            }
        }));
    }
    est.trabalho.append(&mut tarefas);
    est.local::<Local>().fim = fim;
    None
}
