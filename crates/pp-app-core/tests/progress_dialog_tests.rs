//! Batch 5.6: the progress window of the long operations of the controller (`DialogProgress`, the
//! `UserInterface::progress_sink` of the main window). A dialog service of the test stands for the interface: the
//! test closes the dialog as the user's Cancel would; nothing depends on the time.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::OperationInProgressDialogViewModel;
use pp_app_core::user_interface::DialogProgress;
use pp_core::progress::ProgressSink;
use pp_core::services::{DialogService, NonModalDialog};
use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Dialogo {
    vm: Arc<Mutex<dyn Any + Send>>,
    cancelado: Arc<AtomicBool>,
    fechados: Arc<AtomicUsize>,
    fechado: bool,
}

impl NonModalDialog for Dialogo {
    fn view_model(&self) -> Arc<Mutex<dyn Any + Send>> {
        Arc::clone(&self.vm)
    }
    fn is_closed(&self) -> bool {
        self.fechado || self.cancelado.load(Ordering::SeqCst)
    }
    fn closed_programmatically(&self) -> bool {
        self.fechado
    }
    fn result(&self) -> bool {
        false
    }
    fn close(&mut self) {
        if !self.fechado {
            self.fechado = true;
            self.fechados.fetch_add(1, Ordering::SeqCst);
        }
    }
}

#[derive(Default)]
struct Servico {
    vm: Mutex<Option<Arc<Mutex<dyn Any + Send>>>>,
    cancelado: Arc<AtomicBool>,
    fechados: Arc<AtomicUsize>,
    mostrados: AtomicUsize,
}

impl DialogService for Servico {
    fn show_dialog(&self, _view_model: &mut dyn Any) -> bool {
        false
    }
    fn show_owned_dialog(
        &self,
        view_model: Arc<Mutex<dyn Any + Send>>,
        disable_owner: bool,
    ) -> Box<dyn NonModalDialog> {
        assert!(disable_owner, "the progress window disables the main window");
        *self.vm.lock().unwrap() = Some(Arc::clone(&view_model));
        self.mostrados.fetch_add(1, Ordering::SeqCst);
        Box::new(Dialogo {
            vm: view_model,
            cancelado: Arc::clone(&self.cancelado),
            fechados: Arc::clone(&self.fechados),
            fechado: false,
        })
    }
}

fn estado(servico: &Servico) -> (String, Option<f64>) {
    let vm = servico.vm.lock().unwrap().clone().unwrap();
    let g = vm.lock().unwrap();
    let p = g.downcast_ref::<OperationInProgressDialogViewModel>().unwrap();
    (p.information_label.clone(), p.progress_amount)
}

#[test]
fn a_janela_mostra_o_texto_e_a_fracao_e_fecha_no_fim() {
    let servico = Arc::new(Servico::default());
    let mut progresso = DialogProgress::new(Some(Arc::clone(&servico) as Arc<dyn DialogService>));
    progresso.show(true);
    assert_eq!(1, servico.mostrados.load(Ordering::SeqCst));
    assert_eq!((String::new(), Some(0.0)), estado(&servico));
    assert!(!progresso.update("Creating White.pdf...", 0.25));
    assert_eq!(("Creating White.pdf...".to_string(), Some(0.25)), estado(&servico));
    progresso.end();
    assert_eq!(1, servico.fechados.load(Ordering::SeqCst), "closed by the program");
}

#[test]
fn cancelar_a_janela_cancela_a_operacao() {
    let servico = Arc::new(Servico::default());
    let mut progresso = DialogProgress::new(Some(Arc::clone(&servico) as Arc<dyn DialogService>));
    progresso.show(true);
    assert!(!progresso.update("page 1", 0.0));
    servico.cancelado.store(true, Ordering::SeqCst); // the user's Cancel
    assert!(progresso.update("page 2", 0.5));
}

#[test]
fn uma_janela_de_duracao_desconhecida_nao_mostra_fracao() {
    let servico = Arc::new(Servico::default());
    let mut progresso = DialogProgress::new(Some(Arc::clone(&servico) as Arc<dyn DialogService>));
    progresso.show(false);
    assert!(!progresso.update("Reading", 0.7));
    assert_eq!(("Reading".to_string(), None), estado(&servico));
    drop(progresso);
    assert_eq!(1, servico.fechados.load(Ordering::SeqCst), "dropping the progress closes the window");
}

#[test]
fn sem_servico_de_dialogos_nada_e_mostrado_nem_cancelado() {
    let mut progresso = DialogProgress::new(None);
    progresso.show(true);
    assert!(!progresso.update("x", 0.5));
    progresso.end();
}
