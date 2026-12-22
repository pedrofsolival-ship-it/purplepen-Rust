//! The folder chooser of the program (the `OpenFolderPickerAsync` of the platform in C#), asked by "Choose Folder..." of
//! the wizard of the new event and "Select folder..." of the dialogs that create files, and the "Folder" group of those
//! dialogs.
//!
//! The program asks the dialog of the system (`rfd`). Without a window of the program (the tests), a small list of
//! folders drawn with egui takes the place of the dialog that asks for the folder.

use egui::{Key, Modifiers, ScrollArea, Ui};
use pp_app_core::dialogs::support::OutputChoice;
use pp_ui::controlos::{EstiloBotao, botao, botao_opcao, campo_texto, item_lista};
use std::path::PathBuf;

/// The chooser of a folder: the current folder, the text of its path and the folders in it.
pub struct SeletorPasta {
    pasta: PathBuf,
    texto: String,
    subpastas: Vec<String>,
    escolhida: Option<usize>,
}

impl SeletorPasta {
    /// A chooser that starts in `inicial`, or in the folder of the user when it is empty or does not exist.
    pub fn novo(inicial: &str) -> SeletorPasta {
        let mut pasta = PathBuf::from(inicial);
        if inicial.is_empty() || !pasta.is_dir() {
            pasta = std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .filter(|p| p.is_dir())
                .unwrap_or_else(|| PathBuf::from("."));
        }
        let mut s = SeletorPasta { pasta, texto: String::new(), subpastas: Vec::new(), escolhida: None };
        s.ler();
        s
    }

    fn ler(&mut self) {
        self.texto = self.pasta.to_string_lossy().into_owned();
        self.escolhida = None;
        self.subpastas = std::fs::read_dir(&self.pasta)
            .map(|d| {
                let mut v: Vec<String> = d
                    .filter_map(Result::ok)
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| !n.starts_with('.'))
                    .collect();
                v.sort_by_key(|n| n.to_lowercase());
                v
            })
            .unwrap_or_default();
    }

    /// Draws the chooser; `Some(Some(folder))` when a folder was chosen, `Some(None)` for Cancel.
    pub fn desenhar(&mut self, ui: &mut Ui, pedido: &str) -> Option<Option<String>> {
        let mut fim = None;
        let largura = super::largura_disponivel(ui).min(520.0);
        ui.add(egui::Label::new(pedido).wrap());
        ui.horizontal(|ui| {
            if botao(ui, crate::t("FolderChooser_upButton_Text", "Up"), EstiloBotao::Normal).clicked()
                && let Some(pai) = self.pasta.parent()
            {
                self.pasta = pai.to_path_buf();
                self.ler();
            }
            if campo_texto(ui, "pastaTexto", &mut self.texto, largura - 80.0, "").lost_focus()
                && ui.input(|i| i.key_pressed(Key::Enter))
            {
                let p = PathBuf::from(&self.texto);
                if p.is_dir() {
                    self.pasta = p;
                    self.ler();
                }
            }
        });
        ScrollArea::vertical()
            .id_salt("subpastas")
            .max_width(largura)
            .max_height(170.0)
            .min_scrolled_height(170.0)
            .show(ui, |ui| {
                ui.set_width(largura);
                let mut entrar = None;
                for (k, nome) in self.subpastas.iter().enumerate() {
                    let r = item_lista(ui, self.escolhida == Some(k), nome, 0.0);
                    if r.clicked() {
                        self.escolhida = Some(k);
                    }
                    if r.double_clicked() {
                        entrar = Some(nome.clone());
                    }
                }
                if let Some(nome) = entrar {
                    self.pasta = self.pasta.join(nome);
                    self.ler();
                }
            });
        ui.horizontal(|ui| {
            if botao(ui, crate::t("FolderChooser_selectButton_Text", "Select this folder"), EstiloBotao::Primario)
                .clicked()
            {
                let escolhida = match self.escolhida.and_then(|k| self.subpastas.get(k)) {
                    Some(n) => self.pasta.join(n),
                    None => self.pasta.clone(),
                };
                fim = Some(Some(escolhida.to_string_lossy().into_owned()));
            }
            if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                fim = Some(None);
            }
        });
        // Esc closes only the chooser: the key is taken here, so that the dialog under it does not close too.
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && fim.is_none() {
            fim = Some(None);
        }
        fim
    }
}

/// The folder chooser of a dialog (part of [`super::Estado`]).
#[derive(Default)]
pub struct PastaAberta {
    seletor: Option<SeletorPasta>,
    /// The host of the dialogs has the window of the program: the dialog of the system is used.
    sistema: bool,
    /// The title of the dialog of the system that the view asked for in this frame.
    pedido: Option<String>,
    /// The answer of the dialog of the system, for the view to take in the next frame.
    resposta: Option<Option<String>>,
}

impl PastaAberta {
    /// The chooser is open.
    pub fn aberta(&self) -> bool {
        self.seletor.is_some()
    }

    /// Opens a chooser that starts in `inicial` (see [`SeletorPasta::novo`]).
    pub fn abrir(&mut self, ctx: &egui::Context, inicial: &str) {
        self.seletor = Some(SeletorPasta::novo(inicial));
        self.resposta = None;
        // The chooser appears in the next frame, which must not wait for an input of the user.
        ctx.request_repaint();
    }

    /// Draws the chooser, if open, and writes the folder chosen in `destino`. With the dialog of the system nothing is
    /// drawn: the host opens it after the frame ([`PastaAberta::abrir_sistema`]).
    pub fn desenhar(&mut self, ui: &mut Ui, pedido: &str, destino: &mut String) {
        let Some(s) = self.seletor.as_mut() else { return };
        let fim = if self.sistema {
            let resposta = self.resposta.take();
            if resposta.is_none() {
                self.pedido = Some(pedido.to_string());
            }
            resposta
        } else {
            s.desenhar(ui, pedido)
        };
        if let Some(r) = fim {
            if let Some(p) = r {
                *destino = p;
            }
            self.seletor = None;
        }
    }

    /// The host has the window of the program or not (before the view is drawn).
    pub fn usar_sistema(&mut self, sistema: bool) {
        self.sistema = sistema;
    }

    /// Opens the folder dialog of the system, if the view asked for it, and waits for the answer.
    pub fn abrir_sistema(&mut self, ctx: &egui::Context, pai: Option<&eframe::Frame>) {
        let (Some(titulo), Some(s), Some(pai)) = (self.pedido.take(), self.seletor.as_ref(), pai) else { return };
        let escolhida = rfd::FileDialog::new().set_parent(pai).set_title(titulo).set_directory(&s.pasta).pick_folder();
        self.resposta = Some(escolhida.map(|p| p.to_string_lossy().into_owned()));
        ctx.request_repaint();
    }
}

/// The "Folder" group of the dialogs that create files: the folder of the event file, the folder of the map or another
/// folder (a text box and "Select folder...", which opens the chooser). The three options are exclusive
/// (`UseFileDirectory`, `UseMapDirectory`, `UseOtherDirectory`).
pub fn grupo_pasta(ui: &mut Ui, saida: &mut OutputChoice, aberta: &mut PastaAberta) {
    super::grupo_cheio(ui, crate::t("CreateImageFiles_folderGroupBox_Text", "Folder"), |ui| {
        if botao_opcao(
            ui,
            saida.use_file_directory,
            crate::t("CreateImageFiles_coursesDirectory_Text", "Same folder as Purple Pen file"),
        )
        .clicked()
        {
            (saida.use_file_directory, saida.use_map_directory, saida.use_other_directory) = (true, false, false);
        }
        if botao_opcao(
            ui,
            saida.use_map_directory,
            crate::t("CreateImageFiles_mapDirectory_Text", "Same folder as map file"),
        )
        .clicked()
        {
            (saida.use_file_directory, saida.use_map_directory, saida.use_other_directory) = (false, true, false);
        }
        if botao_opcao(ui, saida.use_other_directory, crate::t("CreateImageFiles_otherDirectory_Text", "Other folder"))
            .clicked()
        {
            (saida.use_file_directory, saida.use_map_directory, saida.use_other_directory) = (false, false, true);
        }
        if saida.is_other_directory_visible() {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                campo_texto(ui, "otherDirectoryTextBox", &mut saida.output_directory, 230.0, "");
            });
            if super::botao_a_direita(
                ui,
                crate::t("CreateImageFiles_selectOtherDirectoryButton_Text", "Select folder..."),
                EstiloBotao::Normal,
            ) {
                aberta.abrir(ui.ctx(), &saida.output_directory);
            }
        }
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    /// With the dialog of the system nothing is drawn: the title is asked to the host, and its answer goes to the field
    /// in the next frame (a cancel leaves the field as it was).
    #[test]
    fn a_resposta_do_dialogo_do_sistema_vai_para_o_destino() {
        for (resposta, esperado) in [(Some("escolhida".to_string()), "escolhida"), (None, "anterior")] {
            let mut aberta = PastaAberta::default();
            aberta.usar_sistema(true);
            let mut destino = "anterior".to_string();
            let mut saida = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
                aberta.abrir(ui.ctx(), "");
                aberta.desenhar(ui, "Pedido", &mut destino);
                assert_eq!(aberta.pedido.as_deref(), Some("Pedido"));
                assert!(aberta.aberta());
                aberta.resposta = Some(resposta.clone());
                aberta.desenhar(ui, "Pedido", &mut destino);
                assert!(!aberta.aberta());
            });
            saida.textures_delta.clear();
            assert_eq!(destino, esperado);
        }
    }
}
