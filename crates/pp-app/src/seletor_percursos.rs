//! `CourseSelector` and `CourseSelectorNode` (`AvPurplePen/Views/CourseSelector.axaml.cs`, batch 5.5a): the tree of
//! courses with check boxes of the printing, PDF and export dialogs, with "All" and "None".
//!
//! The control has no view model in C# (its state is in the code-behind); here [`SeletorPercursos`] holds the nodes
//! and reads and writes the [`CourseSelection`] of the dialog view model (`SelectedCourseDesignators`,
//! `VariationChoicesPerCourse`). The event is read once, when the list is loaded, by trying the lock of the
//! controller (the dialog may be open while a command holds it; the list then waits for the next frame).

use crate::dialogos::ServicoDialogos;
use egui::{RichText, ScrollArea, Ui};
use pp_app_core::SharedController;
use pp_app_core::dialogs::SelectVariationsDialogViewModel;
use pp_app_core::dialogs::support::CourseSelection;
use pp_core::event_db::variation::VariationChoices;
use pp_core::event_db::{Course, CourseDesignator, EventDB};
use pp_core::object_store::Id;
use pp_core::services::DialogService;
use pp_core::{misc_text, query_event};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// `MiscText.PartN`.
#[allow(non_snake_case)]
fn PARTE_N() -> &'static str {
    crate::t("MiscText_PartN", "Part {0}")
}

/// The controller without waiting for it; one left poisoned by a panic is free (batch 5.7-2a).
fn tentar(controlador: &SharedController) -> Option<std::sync::MutexGuard<'_, pp_core::controller::Controller>> {
    match controlador.try_lock() {
        Ok(c) => Some(c),
        Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// A node of the tree (`CourseSelectorNode`).
#[derive(Debug, Clone, PartialEq)]
pub struct No {
    /// `Name`.
    pub nome: String,
    /// `Tag`.
    pub tag: CourseDesignator,
    /// `IsChecked`.
    pub marcado: bool,
    /// The parts of the course, if shown (`Children`).
    pub filhos: Vec<No>,
    /// `ShowVariationsButton`.
    pub botao_variacoes: bool,
}

/// The course selector (`CourseSelector`).
#[derive(Debug, Clone)]
pub struct SeletorPercursos {
    /// The top-level nodes (`Nodes`).
    pub nos: Vec<No>,
    carregado: bool,
    /// The course that is left out of the list (`Filter` of the course selector; the current course in "view additional courses").
    pub excluir: Option<Id<Course>>,
    escolha: Escolha,
    /// `ShowAllControls`.
    pub mostrar_todos_controlos: bool,
    /// `ShowCourseParts`.
    pub mostrar_partes: bool,
    /// `ShowVariationChooser`.
    pub mostrar_variacoes: bool,
}

impl Default for SeletorPercursos {
    /// The settings of the print descriptions dialog: all controls, no parts, the variation chooser.
    fn default() -> Self {
        SeletorPercursos {
            nos: Vec::new(),
            carregado: false,
            excluir: None,
            escolha: Escolha::default(),
            mostrar_todos_controlos: true,
            mostrar_partes: false,
            mostrar_variacoes: true,
        }
    }
}

impl SeletorPercursos {
    /// A selector with this configuration (`ShowAllControls`, `ShowCourseParts`, `ShowVariationChooser`, `Filter`).
    pub fn configurado(todos: bool, partes: bool, variacoes: bool, excluir: Option<Id<Course>>) -> SeletorPercursos {
        SeletorPercursos {
            mostrar_todos_controlos: todos,
            mostrar_partes: partes,
            mostrar_variacoes: variacoes,
            excluir,
            ..SeletorPercursos::default()
        }
    }

    /// Builds the nodes from the event (`LoadList`); every node starts checked.
    pub fn carregar(&mut self, event_db: &EventDB) {
        if self.carregado {
            return;
        }
        if self.mostrar_todos_controlos {
            self.nos.push(No {
                nome: misc_text::ALL_CONTROLS().to_string(),
                tag: CourseDesignator::all_controls(),
                marcado: true,
                filhos: Vec::new(),
                botao_variacoes: false,
            });
        }
        for course_id in query_event::sorted_course_ids(event_db, true).unwrap_or_default() {
            if Some(course_id) == self.excluir {
                continue;
            }
            let designator = CourseDesignator::new(course_id);
            let partes = query_event::count_course_parts_with_default(event_db, &designator, true).unwrap_or(1);
            let mut filhos = Vec::new();
            if self.mostrar_partes && partes > 1 {
                for parte in 0..partes {
                    filhos.push(No {
                        nome: PARTE_N().replace("{0}", &(parte + 1).to_string()),
                        tag: CourseDesignator::with_part(course_id, parte),
                        marcado: true,
                        filhos: Vec::new(),
                        botao_variacoes: false,
                    });
                }
            }
            let nome = event_db.get_course(course_id).map(|c| c.name.clone()).unwrap_or_default();
            self.nos.push(No {
                nome,
                tag: designator,
                marcado: true,
                filhos,
                botao_variacoes: self.mostrar_variacoes
                    && query_event::has_variations(event_db, course_id).unwrap_or(false),
            });
        }
        self.carregado = true;
    }

    /// The list was loaded.
    pub fn carregado(&self) -> bool {
        self.carregado
    }

    /// `SelectedCourseDesignators` (getter): the checked courses, or the checked parts of an unchecked course.
    pub fn selecionados(&self) -> Vec<CourseDesignator> {
        let mut lista = Vec::new();
        for no in &self.nos {
            if no.marcado {
                lista.push(no.tag.clone());
            } else {
                lista.extend(no.filhos.iter().filter(|f| f.marcado).map(|f| f.tag.clone()));
            }
        }
        lista
    }

    /// `SelectedCourseDesignators` (setter).
    pub fn definir_selecionados(&mut self, valor: &[CourseDesignator]) {
        for no in &mut self.nos {
            marcar(no, false);
        }
        for no in &mut self.nos {
            if valor.contains(&no.tag) {
                marcar(no, true);
            } else {
                for i in 0..no.filhos.len() {
                    if valor.contains(&no.filhos[i].tag) {
                        marcar_filho(no, i, true);
                    }
                }
            }
        }
    }

    /// "All" (`SelectAll_Click`).
    pub fn todos(&mut self) {
        for no in &mut self.nos {
            marcar(no, true);
        }
    }

    /// "None" (`SelectNone_Click`).
    pub fn nenhum(&mut self) {
        for no in &mut self.nos {
            marcar(no, false);
        }
    }

    /// The answer of the variations dialog (`ChooseVariationsButton_Click`, after `ShowDialogAsync`), when the helper
    /// thread that showed it has finished.
    fn receber_escolha(&mut self, ui: &Ui, selecao: &mut CourseSelection) {
        let Some(rececao) = &self.escolha.0 else { return };
        match rececao.try_recv() {
            Ok((curso, ok, escolhas)) => {
                self.escolha.0 = None;
                if ok {
                    selecao.variation_choices.insert(curso, escolhas);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(30))
            }
            Err(_) => self.escolha.0 = None,
        }
    }

    /// Opens `SelectVariationsDialog` for a course on a helper thread (the interface never waits for a dialog), seeded
    /// with the choices already made.
    fn escolher_variacoes(
        &mut self,
        controlador: &SharedController,
        selecao: &CourseSelection,
        servico: &Arc<ServicoDialogos>,
        curso: Id<Course>,
    ) {
        let Some(c) = tentar(controlador) else { return };
        let mut vm = SelectVariationsDialogViewModel::default();
        vm.set_course_id(c.event_db(), curso);
        drop(c);
        if let Some(existentes) = selecao.variation_choices.get(&curso) {
            vm.set_variation_choices(existentes);
        }
        let servico = Arc::clone(servico);
        let (envio, rececao) = channel();
        std::thread::spawn(move || {
            let ok = servico.show_dialog(&mut vm);
            let _ = envio.send((curso, ok, vm.variation_choices()));
            servico.acordar();
        });
        self.escolha.0 = Some(rececao);
    }

    /// Draws the selector and keeps `selecao` in step with it; loads the list from the event of `controlador`
    /// when it can lock it.
    pub fn desenhar(
        &mut self,
        ui: &mut Ui,
        controlador: &SharedController,
        selecao: &mut CourseSelection,
        servico: &Arc<ServicoDialogos>,
    ) {
        if !self.carregado {
            match tentar(controlador) {
                Some(c) => {
                    self.carregar(c.event_db());
                    self.definir_selecionados(&selecao.selected);
                }
                None => {
                    ui.label(RichText::new("...").weak());
                    ui.ctx().request_repaint();
                    return;
                }
            }
        }
        let antes = self.selecionados();
        self.receber_escolha(ui, selecao);
        let mut pedido: Option<Id<Course>> = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_min_width(220.0);
            ScrollArea::vertical().max_height(160.0).auto_shrink([false, true]).show(ui, |ui| {
                for i in 0..self.nos.len() {
                    ui.horizontal(|ui| {
                        let mut valor = self.nos[i].marcado;
                        if pp_ui::controlos::caixa_marcar(ui, &mut valor, &self.nos[i].nome).changed() {
                            marcar(&mut self.nos[i], valor);
                        }
                        if self.nos[i].botao_variacoes && self.nos[i].marcado {
                            // The variation chooser opens `SelectVariationsDialog` (on a helper thread).
                            let botao = pp_ui::controlos::botao(
                                ui,
                                crate::t("CourseSelector_buttonChooseVariations_Text", "Choose Variations..."),
                                pp_ui::controlos::EstiloBotao::Normal,
                            );
                            if botao.clicked() {
                                pedido = Some(self.nos[i].tag.course_id());
                            }
                        }
                    });
                    for j in 0..self.nos[i].filhos.len() {
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            let mut valor = self.nos[i].filhos[j].marcado;
                            let nome = self.nos[i].filhos[j].nome.clone();
                            if pp_ui::controlos::caixa_marcar(ui, &mut valor, &nome).changed() {
                                marcar_filho(&mut self.nos[i], j, valor);
                            }
                        });
                    }
                }
            });
        });
        ui.columns(2, |colunas| {
            if pp_ui::controlos::botao(
                &mut colunas[0],
                crate::t("CourseSelector_selectAll_Text", "All"),
                pp_ui::controlos::EstiloBotao::Normal,
            )
            .clicked()
            {
                self.todos();
            }
            if pp_ui::controlos::botao(
                &mut colunas[1],
                crate::t("CourseSelector_selectNone_Text", "None"),
                pp_ui::controlos::EstiloBotao::Normal,
            )
            .clicked()
            {
                self.nenhum();
            }
        });
        let depois = self.selecionados();
        if depois != antes {
            selecao.selected = depois;
        }
        if let Some(curso) = pedido {
            self.escolher_variacoes(controlador, selecao, servico, curso);
        }
    }
}

/// Sets `IsChecked` of a node and of all its children (the setter, from the node itself).
pub fn marcar(no: &mut No, valor: bool) {
    no.marcado = valor;
    for f in &mut no.filhos {
        f.marcado = valor;
    }
}

/// Sets `IsChecked` of a child; the parent becomes checked when all its children are (`UpdateFromChildren`).
pub fn marcar_filho(no: &mut No, indice: usize, valor: bool) {
    if let Some(f) = no.filhos.get_mut(indice) {
        f.marcado = valor;
    }
    no.marcado = no.filhos.iter().all(|f| f.marcado);
}

/// The answer of the variations dialog that a helper thread is showing (not copied with the selector).
#[derive(Default)]
struct Escolha(Option<Receiver<(Id<Course>, bool, VariationChoices)>>);

impl Clone for Escolha {
    fn clone(&self) -> Self {
        Escolha(None)
    }
}

impl std::fmt::Debug for Escolha {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Escolha(pendente)" } else { "Escolha(-)" })
    }
}
