#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! `purple-pen`: the Purple Pen program in egui (batch 5.5a). The first argument, if any, is a `.ppen` file to open,
//! possibly followed by `-recovery <copy>` after a failure (`CommandLineOptions`, see [`pp_app::recuperacao`]);
//! without it the initial screen is shown.

use pp_app::app::PurplePenApp;
use pp_app::servicos::Configuracao;
use pp_app::{Programa, ecra_inicial, janela_principal, metricas};

/// The icon of the window (`Assets/AppIcon/PurplePenBeta.32x32.png`).
fn icone() -> Option<egui::IconData> {
    let png = include_bytes!("../../../assets/AppIcon/PurplePenBeta.32x32.png");
    let img = pp_app::menus::descodificar_png(png)?;
    let rgba = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    Some(egui::IconData { rgba, width: img.size[0] as u32, height: img.size[1] as u32 })
}

fn main() -> eframe::Result {
    // `CrashHandler.InstallProcessHandlers`: before anything else (batch 5.7-2a).
    pp_app::falhas::instalar_gancho();
    metricas::iniciar();
    let cfg = Configuracao::do_ambiente();
    if let Err(e) = cfg.iniciar() {
        // No console in the release build for Windows: log and message box (see the function).
        pp_app::servicos::comunicar_erro_arranque(&cfg, &e);
    }
    // `InitUILanguage` (batch 6.1): the language of the settings, or else the one of the system.
    pp_app::servicos::iniciar_idioma();
    // The printing of the system (batch 5.6): the default printer of Windows, changed with "Change Printer...".
    pp_app::servicos::definir_impressao(Some(pp_app::servicos::impressao_do_sistema()));
    ganchos::iniciar_impressoras();
    // The copies of the work kept by earlier failures and never restored (`PurgeStaleSnapshots`).
    let raiz = pp_app::recuperacao::pasta_raiz();
    pp_app::recuperacao::purgar_antigas(&raiz, pp_app::recuperacao::IDADE_MAXIMA);
    // `CommandLineOptions`; the event of the measurements (`PROTO_FICHEIRO`) when there is no argument.
    let mut opcoes = pp_app::recuperacao::Opcoes::ler(std::env::args().skip(1));
    if opcoes.ficheiro.is_none() {
        opcoes.ficheiro = ganchos::ficheiro();
    }
    // The minimum size of the main window is the smallest one where every menu, button and text still shows whole (they
    // wrap or scroll below the default size).
    let (tamanho, minimo, titulo, redimensionavel) = if opcoes.ficheiro.is_some() {
        (janela_principal::TAMANHO, janela_principal::TAMANHO_MINIMO, "Purple Pen", true)
    } else {
        (ecra_inicial::TAMANHO, ecra_inicial::TAMANHO, ecra_inicial::TITULO(), false)
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(tamanho)
        .with_min_inner_size(minimo)
        .with_title(titulo)
        .with_resizable(redimensionavel);
    if let Some(i) = icone() {
        viewport = viewport.with_icon(i);
    }
    // The clipboard keys are converted by the program (see `menus::converter_teclas_area_transferencia`).
    let options = eframe::NativeOptions { viewport, centered: true, clipboard_shortcuts: false, ..Default::default() };
    eframe::run_native(
        "Purple Pen",
        options,
        Box::new(move |cc| {
            let escuro = ganchos::tema_escuro();
            pp_ui::aplicar(&cc.egui_ctx, if escuro { pp_ui::Modo::Escuro } else { pp_ui::Modo::Claro });
            Ok(Box::new(Programa(PurplePenApp::com_opcoes(&cc.egui_ctx, cfg, opcoes))))
        }),
    )
}

/// The `PROTO_*` test hooks of the captures and of the measurements; they act only with the feature `galeria`
/// ([`pp_app::gancho`]).
mod ganchos {
    /// `PROTO_IMPRESSORAS` (batch 6.0): the list of the printers as this process, without a console in the release
    /// build, gets it ("Change Printer..."), written to the given file by a thread of its own. Whether it started.
    pub fn iniciar_impressoras() -> bool {
        let Some(ficheiro) = pp_app::gancho("PROTO_IMPRESSORAS").filter(|f| !f.is_empty()) else {
            return false;
        };
        std::thread::spawn(move || {
            let texto = match pp_pdf::system_printing::installed_printers() {
                Ok(p) => format!("OMISSAO {:?}\n{}\n", p.default, p.names.join("\n")),
                Err(e) => format!("ERRO {e}\n"),
            };
            let _ = std::fs::write(ficheiro, texto);
        });
        true
    }

    /// `PROTO_FICHEIRO`: the event of the measurements (`measure.ps1` starts the program without arguments).
    pub fn ficheiro() -> Option<String> {
        pp_app::gancho("PROTO_FICHEIRO").filter(|f| !f.is_empty())
    }

    /// `PROTO_THEME=dark`: starts with the dark theme.
    pub fn tema_escuro() -> bool {
        pp_app::gancho("PROTO_THEME").is_some_and(|t| t == "dark")
    }
}

#[cfg(test)]
mod testes {
    /// Without the feature `galeria` no hook acts, whatever the environment says (`pp_app::gancho`).
    #[cfg(not(feature = "galeria"))]
    #[test]
    fn sem_a_funcionalidade_galeria_os_ganchos_de_ensaio_nao_atuam() {
        use super::ganchos;
        assert_eq!(ganchos::ficheiro(), None);
        assert!(!ganchos::tema_escuro());
        assert!(!ganchos::iniciar_impressoras());
    }
}
