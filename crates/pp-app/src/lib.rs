//! The Purple Pen program in egui (phase 5, batch 5.5a): the start (`Program.cs`, `App.axaml.cs`), the initial
//! screen, the main window with its menus, toolbar, tabs, status bar, panels and map, and the dialog service.
//!
//! - [`app`]: the application, one frame at a time ([`app::PurplePenApp::frame`]), also without window (tests);
//! - [`nucleo`]: the worker thread of the main window view model (why the dialogs need it: see the module);
//! - [`falhas`]: the panics of the worker thread and the crash dialog (`CrashHandler`);
//! - [`dialogos`]: the dialog service (`IDialogService`, `ViewLocator`) and the dialog views of this batch;
//! - [`menus`], [`menus_gerados`]: the menus, toolbar and keys, generated from `MainWindow.axaml`;
//! - [`janela_principal`], [`paineis`], [`ecra_inicial`], [`seletor_percursos`], [`seletor_ficheiros`]: the views;
//! - [`servicos`]: the folders, settings, fonts and services; [`metricas`]: the measurements.

/// The text of a key of `UIText` in the current language (batch 6.1), or the English text given when the key is missing.
/// The views write their texts as `crate::t("Key", "English text")`.
pub fn t(chave: &str, ingles: &'static str) -> &'static str {
    pp_core::textos::ui(chave, ingles)
}

/// The value of a `PROTO_*` hook (the variables of the captures of the gallery and of the measurements: `PROTO_COMANDO`,
/// `PROTO_DIALOGO`, `PROTO_FICHEIRO`, `PROTO_METRICS`, ...). Batch 5.7-2d, M6: they act only in a build with the feature
/// `galeria` (off in the distribution); without it every hook is absent, whatever the environment says, so that a stray
/// variable cannot change an event, open a file or write to a path.
pub fn gancho(nome: &str) -> Option<String> {
    if cfg!(feature = "galeria") { std::env::var(nome).ok() } else { None }
}

#[cfg(test)]
mod testes {
    /// M6: `PATH` is set in every environment that runs the tests; a hook that read it directly (the old code) would be
    /// present in the build without the feature. The test fails if the gate is removed.
    #[test]
    fn os_ganchos_so_existem_com_a_feature_galeria() {
        assert!(std::env::var("PATH").is_ok(), "the test needs PATH");
        assert_eq!(cfg!(feature = "galeria"), super::gancho("PATH").is_some());
    }
}

pub mod app;
pub mod atualizacao;
pub mod dialogos;
pub mod ecra_inicial;
pub mod falhas;
pub mod galeria;
pub mod janela_principal;
pub mod janelas;
pub mod menus;
pub mod menus_gerados;
pub mod metricas;
pub mod nucleo;
pub mod paineis;
pub mod painel_mapa;
pub mod painel_rotas;
pub mod recorte_imagem;
pub mod recuperacao;
pub mod relatorio_erro;
pub mod seletor_ficheiros;
pub mod seletor_percursos;
pub mod servicos;
pub mod teclas_menu;

/// The eframe program: the application in a window.
pub struct Programa(pub app::PurplePenApp);

impl eframe::App for Programa {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        menus::converter_teclas_area_transferencia(ctx, &mut raw_input.events);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.0.frame_com_pai(ui, Some(frame));
    }
}
