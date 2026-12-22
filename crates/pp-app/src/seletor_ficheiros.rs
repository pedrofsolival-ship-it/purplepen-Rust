//! A file chooser drawn with egui (batch 5.5a), for `FileOpenSingleViewModel` and `FileSaveViewModel`.
//!
//! The program asks the dialog of the system (`rfd`); this chooser, drawn with egui, stays for the tests. It lists the folder, filtered by the patterns of the dialog ("name|*.ppen;*.xml|..."),
//! with a field for the name and the folder. The overwrite prompt of a save is a second click on OK.

use egui::{RichText, ScrollArea, Ui};
use pp_app_core::dialogs::FileSaveViewModel;
use pp_core::user_settings::UserSettings;
use std::path::{Path, PathBuf};

/// The state of the chooser.
#[derive(Debug, Clone)]
pub struct SeletorFicheiros {
    gravar: bool,
    pasta: PathBuf,
    nome: String,
    filtros: Vec<(String, Vec<String>)>,
    filtro: usize,
    extensao: String,
    confirmar_substituir: bool,
    a_confirmar: Option<PathBuf>,
    entradas: Option<Vec<(String, bool)>>,
    pasta_texto: String,
    /// The chooser of the system is used (the one drawn with egui is only for the tests).
    nativo: bool,
}

/// "Purple Pen Files|*.ppen|All files|*.*" gives the names and patterns.
pub fn ler_filtros(texto: &str) -> Vec<(String, Vec<String>)> {
    let partes: Vec<&str> = texto.split('|').collect();
    partes
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| (c[0].to_string(), c[1].split(';').map(|p| p.trim().to_lowercase()).collect()))
        .collect()
}

/// The name matches one of the patterns ("*.ppen", "*.*", "*").
pub fn corresponde(nome: &str, padroes: &[String]) -> bool {
    let nome = nome.to_lowercase();
    padroes.iter().any(|p| {
        if p == "*" || p == "*.*" {
            true
        } else if let Some(ext) = p.strip_prefix("*.") {
            nome.rsplit_once('.').is_some_and(|(_, e)| e == ext)
        } else {
            nome == *p
        }
    })
}

/// The filter (from 0) of a file chosen to save: the only one that names the extension of the file, or `atual` when no
/// filter or more than one does. The file dialog of the system (`rfd`) does not tell which filter the user chose.
pub fn filtro_do_ficheiro(filtros: &[(String, Vec<String>)], caminho: &Path, atual: usize) -> usize {
    let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut iguais = filtros
        .iter()
        .enumerate()
        .filter(|(_, (_, padroes))| !padroes.iter().any(|p| p == "*" || p == "*.*") && corresponde(&nome, padroes))
        .map(|(i, _)| i);
    match (iguais.next(), iguais.next()) {
        (Some(i), None) => i,
        _ => atual,
    }
}

/// The folder of the last event, or the current folder.
fn pasta_inicial() -> PathBuf {
    UserSettings::current()
        .last_loaded_file
        .as_deref()
        .and_then(|f| Path::new(f).parent().map(Path::to_path_buf))
        .filter(|p| p.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default()
}

impl SeletorFicheiros {
    /// A chooser of a file to open.
    pub fn abrir(filtros: &str, filtro_inicial: i32) -> SeletorFicheiros {
        let filtros = ler_filtros(filtros);
        let filtro = (filtro_inicial.max(1) as usize - 1).min(filtros.len().saturating_sub(1));
        let pasta = pasta_inicial();
        SeletorFicheiros {
            gravar: false,
            pasta_texto: pasta.to_string_lossy().into_owned(),
            pasta,
            nome: String::new(),
            filtros,
            filtro,
            extensao: String::new(),
            confirmar_substituir: false,
            a_confirmar: None,
            entradas: None,
            nativo: !cfg!(test),
        }
    }

    /// A chooser of a file to save.
    pub fn gravar(vm: &FileSaveViewModel) -> SeletorFicheiros {
        let mut s = SeletorFicheiros::abrir(&vm.file_filters, vm.file_filter_index);
        s.gravar = true;
        if let Some(pasta) = vm.initial_directory.as_deref().map(PathBuf::from).filter(|p| p.is_dir()) {
            s.pasta_texto = pasta.to_string_lossy().into_owned();
            s.pasta = pasta;
        }
        s.nome = vm.suggested_file_name.clone().unwrap_or_default();
        s.extensao = vm.default_extension.clone();
        s.confirmar_substituir = vm.show_overwrite_prompt;
        s
    }

    /// The chosen file, with the default extension added to a name without one.
    pub fn escolhido(&self) -> Option<String> {
        if self.nome.trim().is_empty() {
            return None;
        }
        let mut caminho = self.pasta.join(self.nome.trim());
        if self.gravar && caminho.extension().is_none() && !self.extensao.is_empty() {
            caminho.set_extension(&self.extensao);
        }
        Some(caminho.to_string_lossy().into_owned())
    }

    /// The filter chosen, from 1.
    pub fn filtro_escolhido(&self) -> i32 {
        self.filtro as i32 + 1
    }

    fn ler_pasta(&mut self) {
        let padroes = self.filtros.get(self.filtro).map(|f| f.1.clone()).unwrap_or_else(|| vec!["*".to_string()]);
        let mut lista: Vec<(String, bool)> = std::fs::read_dir(&self.pasta)
            .map(|it| {
                it.filter_map(Result::ok)
                    .filter_map(|e| {
                        let nome = e.file_name().to_string_lossy().into_owned();
                        let pasta = e.file_type().ok()?.is_dir();
                        (pasta || corresponde(&nome, &padroes)).then_some((nome, pasta))
                    })
                    .collect()
            })
            .unwrap_or_default();
        lista.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        self.entradas = Some(lista);
    }

    fn mudar_pasta(&mut self, pasta: PathBuf) {
        self.pasta_texto = pasta.to_string_lossy().into_owned();
        self.pasta = pasta;
        self.entradas = None;
        self.a_confirmar = None;
    }

    /// Opens the file dialog of the system and waits for it: `Some(true)` with a file chosen, `Some(false)` when it is
    /// cancelled. The filters are those of the dialog; a filter with `*.*` shows every file.
    fn dialogo_do_sistema(&mut self, pai: Option<&eframe::Frame>) -> Option<bool> {
        let mut dialogo = rfd::FileDialog::new();
        if let Some(pai) = pai {
            dialogo = dialogo.set_parent(pai);
        }
        for (nome, padroes) in &self.filtros {
            let mut extensoes: Vec<&str> =
                padroes.iter().filter_map(|p| p.strip_prefix("*.")).filter(|e| *e != "*").collect();
            // Other names of the same picture files (JPEG, TIFF): the program reads them by their content.
            if extensoes.contains(&"jpg") {
                extensoes.extend(["jfif", "jpe", "jif"]);
            }
            if padroes.iter().any(|p| p == "*.*" || p == "*") {
                continue;
            }
            dialogo = dialogo.add_filter(nome.as_str(), &extensoes);
        }
        if self.pasta.is_dir() {
            dialogo = dialogo.set_directory(&self.pasta);
        }
        if self.gravar {
            if !self.nome.trim().is_empty() {
                dialogo = dialogo.set_file_name(self.nome.trim());
            }
            let Some(mut caminho) = dialogo.save_file() else { return Some(false) };
            if caminho.extension().is_none() && !self.extensao.is_empty() {
                caminho.set_extension(&self.extensao);
            }
            self.filtro = filtro_do_ficheiro(&self.filtros, &caminho, self.filtro);
            self.escolher(&caminho);
        } else {
            let Some(caminho) = dialogo.pick_file() else { return Some(false) };
            self.escolher(&caminho);
        }
        Some(true)
    }

    /// The folder and the name of a path chosen in the dialog of the system.
    fn escolher(&mut self, caminho: &Path) {
        self.pasta = caminho.parent().map(Path::to_path_buf).unwrap_or_default();
        self.nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    }

    /// Draws the chooser; `Some(true)` for OK with a name, `Some(false)` for Cancel.
    pub fn desenhar(&mut self, ui: &mut Ui, pai: Option<&eframe::Frame>) -> Option<bool> {
        if self.nativo {
            return self.dialogo_do_sistema(pai);
        }
        if self.entradas.is_none() {
            self.ler_pasta();
        }
        ui.set_min_width(520.0_f32.min(ui.ctx().content_rect().width() - 40.0));
        ui.label(
            RichText::new(if self.gravar { "Save As" } else { crate::t("MainFrame_openToolStripButton_Text", "Open") })
                .strong(),
        );
        ui.horizontal(|ui| {
            if ui.button("Up").clicked()
                && let Some(acima) = self.pasta.parent().map(Path::to_path_buf)
            {
                self.mudar_pasta(acima);
            }
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.pasta_texto)
                    .desired_width((ui.available_width() - 8.0).clamp(120.0, 440.0)),
            );
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let p = PathBuf::from(self.pasta_texto.clone());
                if p.is_dir() {
                    self.mudar_pasta(p);
                }
            }
        });
        let mut abrir_pasta = None;
        let mut duplo = false;
        // The list gives way on short screens so the name row and OK/Cancel stay in view.
        let altura_lista = (ui.ctx().content_rect().height() - 230.0).clamp(80.0, 260.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ScrollArea::vertical()
                .max_height(altura_lista)
                .min_scrolled_height(altura_lista)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (nome, pasta) in self.entradas.clone().unwrap_or_default() {
                        let texto = if pasta { format!("[{nome}]") } else { nome.clone() };
                        let r = ui.selectable_label(!pasta && self.nome == nome, texto);
                        if r.double_clicked() {
                            if pasta {
                                abrir_pasta = Some(self.pasta.join(&nome));
                            } else {
                                self.nome = nome.clone();
                                duplo = true;
                            }
                        } else if r.clicked() && !pasta {
                            self.nome = nome.clone();
                            self.a_confirmar = None;
                        }
                    }
                });
        });
        if let Some(p) = abrir_pasta {
            self.mudar_pasta(p);
        }
        ui.horizontal(|ui| {
            ui.label("File name:");
            ui.add(egui::TextEdit::singleline(&mut self.nome).desired_width(300.0));
            let antes = self.filtro;
            egui::ComboBox::from_id_salt("pp-filtro")
                .selected_text(self.filtros.get(self.filtro).map(|f| f.0.clone()).unwrap_or_default())
                .show_ui(ui, |ui| {
                    for (i, (nome, _)) in self.filtros.iter().enumerate() {
                        ui.selectable_value(&mut self.filtro, i, nome);
                    }
                });
            if antes != self.filtro {
                self.entradas = None;
            }
        });
        if let Some(caminho) = &self.a_confirmar {
            ui.label(
                RichText::new(format!("{} already exists. Click OK again to replace it.", caminho.display()))
                    .color(ui.visuals().warn_fg_color),
            );
        }
        let fim = crate::dialogos::botoes_ok_cancelar(ui).or(duplo.then_some(true))?;
        if !fim {
            return Some(false);
        }
        let escolhido = PathBuf::from(self.escolhido()?);
        if escolhido.is_dir() {
            self.mudar_pasta(escolhido);
            self.nome.clear();
            return None;
        }
        if !self.gravar && !escolhido.is_file() {
            return None;
        }
        if self.gravar
            && self.confirmar_substituir
            && escolhido.is_file()
            && self.a_confirmar.as_ref() != Some(&escolhido)
        {
            self.a_confirmar = Some(escolhido);
            return None;
        }
        Some(true)
    }
}
