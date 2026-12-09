//! Gallery of the Semi theme in egui (batch 5.3): type scale, colors, buttons, check boxes, radio buttons, sliders,
//! text fields, combo box, menu, tool tip, tabs, list, tree, scroll bar, data grid and the nine icons, in light mode,
//! dark mode or following the system. Every state (rest, pointer over, pressed, disabled, focus) is painted side by
//! side with the same painting functions of the live controls.
//!
//! Run: `cargo run -p pp-ui --example pp-ui-galeria`. Environment (for the captures): `PROTO_THEME` (light, dark,
//! system), `PROTO_SCENE` (tipografia, botoes, campos, icones), `PROTO_METRICS` (file that receives the line
//! `first_map_frame_ms=...` after the first frame, the signal that `capture.ps1` waits for).

use egui::{Align2, Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use pp_ui::controlos::{self as ct, Estado, EstiloBotao};
use pp_ui::icones::{self, Icone};
use pp_ui::tema::{Cores, Modo, fonte, fonte_media, fonte_negrito, tipografia};

const PAGINAS: [(&str, &str); 4] = [
    ("tipografia", "Tipografia e cores"),
    ("botoes", "Botões e opções"),
    ("campos", "Campos, listas e menus"),
    ("icones", "Ícones"),
];

struct Galeria {
    pagina: usize,
    modo: Modo,
    marcada: bool,
    opcao: usize,
    valor: f32,
    texto: String,
    separador: usize,
    escolhido: usize,
    grelha: Option<usize>,
    combo: usize,
    inicio: std::time::Instant,
    metricas: Option<String>,
    primeira: bool,
}

impl Galeria {
    fn novo(cc: &eframe::CreationContext<'_>) -> Self {
        let modo = match std::env::var("PROTO_THEME").unwrap_or_default().to_lowercase().as_str() {
            "dark" | "escuro" => Modo::Escuro,
            "system" | "sistema" => Modo::Sistema,
            _ => Modo::Claro,
        };
        pp_ui::aplicar(&cc.egui_ctx, modo);
        let cena = std::env::var("PROTO_SCENE").unwrap_or_default();
        Galeria {
            pagina: PAGINAS.iter().position(|p| p.0 == cena).unwrap_or(0),
            modo,
            marcada: true,
            opcao: 1,
            valor: 0.4,
            texto: "Percurso 1".into(),
            separador: 1,
            escolhido: 1,
            grelha: Some(1),
            combo: 0,
            inicio: std::time::Instant::now(),
            metricas: std::env::var("PROTO_METRICS").ok().filter(|s| !s.is_empty()),
            primeira: true,
        }
    }
}

const ESTADOS: [(&str, Estado, bool); 5] = [
    ("Repouso", Estado::Normal, false),
    ("Rato por cima", Estado::Sobre, false),
    ("Premido", Estado::Premido, false),
    ("Desativado", Estado::Inativo, false),
    ("Foco", Estado::Normal, true),
];

fn titulo(ui: &mut Ui, texto: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(texto).font(fonte_negrito(tipografia::TITULO)));
    ui.add_space(2.0);
}

fn rotulo(ui: &mut Ui, texto: &str) {
    ui.label(RichText::new(texto).font(fonte(tipografia::LEGENDA)).color(Cores::do_ui(ui).text_secondary));
}

/// A grid of the five states, `celula` painting one cell.
fn estados(
    ui: &mut Ui,
    nome: &str,
    larg: f32,
    alt: f32,
    mut celula: impl FnMut(&egui::Painter, Rect, Estado, bool, &Cores),
) {
    let c = *Cores::do_ui(ui);
    ui.horizontal(|ui| {
        ui.allocate_ui(vec2(110.0, alt), |ui| {
            ui.set_min_width(110.0);
            ui.label(RichText::new(nome).font(fonte(tipografia::PEQUENO)).color(c.text_secondary));
        });
        for (_, estado, foco) in ESTADOS {
            let (rect, _) = ui.allocate_exact_size(vec2(larg, alt), Sense::hover());
            celula(ui.painter(), rect, estado, foco, &c);
        }
    });
}

fn cabecalho_estados(ui: &mut Ui, larg: f32) {
    ui.horizontal(|ui| {
        ui.add_space(110.0 + ui.spacing().item_spacing.x);
        for (nome, _, _) in ESTADOS {
            ui.allocate_ui(vec2(larg, 14.0), |ui| {
                ui.set_min_width(larg);
                rotulo(ui, nome);
            });
        }
    });
}

fn pagina_tipografia(ui: &mut Ui) {
    let c = *Cores::do_ui(ui);
    titulo(ui, "Escala tipográfica (Inter; Source Sans 3 como alternativa)");
    for (chave, t) in tipografia::ESCALA {
        ui.horizontal(|ui| {
            ui.allocate_ui(vec2(190.0, 20.0), |ui| {
                ui.set_min_width(190.0);
                rotulo(ui, &format!("{chave}  {t} px"));
            });
            ui.label(RichText::new("Percurso de orientação, controlo 31 (Ação de partida)").font(fonte(t)));
        });
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Regular: texto corrente").font(fonte(13.0)));
    ui.label(RichText::new("Medium: botões e separador escolhido").font(fonte_media(13.0)));
    ui.label(RichText::new("SemiBold: cabeçalhos do assistente e das grelhas").font(fonte_negrito(13.0)));
    titulo(ui, "Cores do tema (modo atual)");
    let pares = c.pares();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
        for (nome, cor) in pares.iter().take(24) {
            ui.vertical(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(88.0, 26.0), Sense::hover());
                ui.painter().rect(rect, 6.0, *cor, Stroke::new(1.0, c.border), egui::StrokeKind::Inside);
                ui.label(RichText::new(nome.trim_start_matches("Semi")).font(fonte(10.0)).color(c.text_secondary));
            });
        }
    });
}

fn pagina_botoes(ui: &mut Ui, g: &mut Galeria) {
    titulo(ui, "Botões (estados)");
    cabecalho_estados(ui, 128.0);
    for (nome, estilo) in
        [("Normal", EstiloBotao::Normal), ("Principal (diálogo)", EstiloBotao::Primario), ("Barra", EstiloBotao::Barra)]
    {
        estados(ui, nome, 128.0, 30.0, |p, rect, estado, foco, c| {
            let r = Rect::from_center_size(rect.center(), vec2(110.0, 24.0));
            ct::pintar_botao(p, r, "Guardar", estilo, estado, foco, c);
        });
    }
    estados(ui, "Botão de ajuda", 128.0, 30.0, |p, rect, estado, _foco, c| {
        ct::pintar_ajuda(p, Rect::from_center_size(rect.center(), vec2(26.0, 26.0)), estado, c);
    });
    titulo(ui, "Caixas de seleção e botões de opção (estados)");
    cabecalho_estados(ui, 128.0);
    for (nome, marcada) in [("Caixa vazia", false), ("Caixa marcada", true)] {
        estados(ui, nome, 128.0, 26.0, |p, rect, estado, foco, c| {
            ct::pintar_caixa(
                p,
                Rect::from_min_size(rect.min + vec2(4.0, 0.0), vec2(110.0, 26.0)),
                "Opção",
                marcada,
                estado,
                foco,
                c,
            )
        });
    }
    for (nome, esc) in [("Opção vazia", false), ("Opção escolhida", true)] {
        estados(ui, nome, 128.0, 26.0, |p, rect, estado, foco, c| {
            ct::pintar_opcao(
                p,
                Rect::from_min_size(rect.min + vec2(4.0, 0.0), vec2(110.0, 26.0)),
                "Opção",
                esc,
                estado,
                foco,
                c,
            )
        });
    }
    titulo(ui, "Deslizador (estados)");
    cabecalho_estados(ui, 128.0);
    for (nome, lado) in [("Deslizador 16", 16.0), ("Barra de estado 12", 12.0)] {
        estados(ui, nome, 128.0, 26.0, |p, rect, estado, foco, c| {
            ct::pintar_deslizador(
                p,
                Rect::from_min_size(rect.min + vec2(4.0, 5.0), vec2(112.0, 16.0)),
                0.4,
                lado,
                estado,
                foco,
                c,
            )
        });
    }
    titulo(ui, "Controlos vivos (use o rato e o teclado)");
    ui.horizontal(|ui| {
        let r1 = ct::botao(ui, "Abrir…", EstiloBotao::Normal);
        ct::dica(ui, r1, "Abre um evento existente (Ctrl+O)");
        ct::botao(ui, "OK", EstiloBotao::Primario);
        ct::botao_ajuda(ui);
        ui.add_enabled_ui(false, |ui| ct::botao(ui, "Desativado", EstiloBotao::Normal));
        for i in [Icone::Abrir, Icone::Guardar, Icone::Anular, Icone::Refazer, Icone::Eliminar] {
            let r = ct::botao_icone(ui, i, 16.0);
            ct::dica(ui, r, i.nome());
        }
    });
    ui.horizontal(|ui| {
        ct::caixa_marcar(ui, &mut g.marcada, "Mostrar pernadas");
        for (i, n) in ["Percurso", "Variação", "Relé"].iter().enumerate() {
            if ct::botao_opcao(ui, g.opcao == i, n).clicked() {
                g.opcao = i;
            }
        }
        ct::deslizador(ui, &mut g.valor, 0.0..=1.0, 160.0, 16.0);
        ui.label(format!("{:.0} %", g.valor * 100.0));
    });
}

fn chevron(p: &egui::Painter, centro: egui::Pos2, aberto: bool, cor: Color32) {
    let pts = if aberto {
        vec![centro + vec2(-3.0, -1.5), centro + vec2(0.0, 1.5), centro + vec2(3.0, -1.5)]
    } else {
        vec![centro + vec2(-1.5, -3.0), centro + vec2(1.5, 0.0), centro + vec2(-1.5, 3.0)]
    };
    p.add(egui::Shape::line(pts, Stroke::new(1.4, cor)));
}

fn pagina_campos(ui: &mut Ui, g: &mut Galeria) {
    let c = *Cores::do_ui(ui);
    titulo(ui, "Campos de texto (estados)");
    ui.horizontal(|ui| {
        for (nome, estado, foco, erro) in [
            ("Repouso", Estado::Normal, false, false),
            ("Rato por cima", Estado::Sobre, false, false),
            ("Foco", Estado::Normal, true, false),
            ("Erro", Estado::Normal, false, true),
            ("Desativado", Estado::Inativo, false, false),
        ] {
            ui.vertical(|ui| {
                rotulo(ui, nome);
                let (rect, _) = ui.allocate_exact_size(vec2(150.0, 24.0), Sense::hover());
                ct::pintar_campo(ui.painter(), rect, estado, foco, erro, &c);
                let cor = if estado == Estado::Inativo { c.text_disabled } else { c.text };
                ui.painter().text(
                    rect.left_center() + vec2(9.0, 0.0),
                    Align2::LEFT_CENTER,
                    "Percurso 1",
                    fonte(13.0),
                    cor,
                );
            });
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ct::campo_texto(ui, "texto", &mut g.texto, 200.0, "Nome do percurso");
        egui::ComboBox::from_id_salt("combo")
            .width(160.0)
            .selected_text(["Evento de exemplo", "Relé", "Estafeta"][g.combo])
            .show_ui(ui, |ui| {
                for (i, n) in ["Evento de exemplo", "Relé", "Estafeta"].iter().enumerate() {
                    ui.selectable_value(&mut g.combo, i, *n);
                }
            });
        ui.menu_button("Editar", |ui| {
            let _ = ui.button("Anular");
            let _ = ui.button("Refazer");
            ui.separator();
            let _ = ui.button("Copiar");
        });
    });
    ui.add_space(8.0);
    ui.columns(3, |col| {
        col[0].label(RichText::new("Separadores").font(fonte_negrito(13.0)));
        ct::separadores(&mut col[0], &mut g.separador, &["Percursos", "Controlos", "Mapa"]);
        col[0].add_space(8.0);
        col[0].label(RichText::new("Lista e árvore").font(fonte_negrito(13.0)));
        egui::Frame::new().stroke(Stroke::new(1.0, c.border)).corner_radius(8).fill(c.input_bg).inner_margin(4).show(
            &mut col[0],
            |ui| {
                for (i, n) in ["Percurso A", "Percurso B", "Percurso C"].iter().enumerate() {
                    if ct::item_lista(ui, g.escolhido == i, n, 0.0).clicked() {
                        g.escolhido = i;
                    }
                }
                let r = ct::item_lista(ui, false, "Variação 1", metricas_recuo());
                chevron(ui.painter(), pos2(r.rect.min.x + 6.0, r.rect.center().y), true, c.text_secondary);
                let r = ct::item_lista(ui, false, "Parte 2", 2.0 * metricas_recuo());
                chevron(
                    ui.painter(),
                    pos2(r.rect.min.x + metricas_recuo() + 6.0, r.rect.center().y),
                    false,
                    c.text_secondary,
                );
            },
        );
        col[1].label(RichText::new("Menu (estados dos itens)").font(fonte_negrito(13.0)));
        menu_estatico(&mut col[1], &c);
        col[2].label(RichText::new("Dica (tooltip) e barra de deslocamento").font(fonte_negrito(13.0)));
        col[2].horizontal(|ui| ct::quadro_dica(ui, "Adiciona um controlo ao percurso atual"));
        col[2].add_space(8.0);
        egui::ScrollArea::vertical().max_height(86.0).id_salt("scroll").show(&mut col[2], |ui| {
            for i in 1..=14 {
                ui.label(format!("Linha de texto {i}"));
            }
        });
    });
    titulo(ui, "Grelha de dados (cabeçalho e linhas)");
    let linhas: Vec<Vec<String>> = vec![
        vec!["31".into(), "31".into(), "Partida".into()],
        vec!["32".into(), "132".into(), "Controlo".into()],
        vec!["33".into(), "133".into(), "Controlo".into()],
        vec!["34".into(), "34".into(), "Chegada".into()],
    ];
    ct::grelha(ui, "grelha", &[("Original", 120.0), ("Novo código", 160.0), ("Tipo", 220.0)], &linhas, &mut g.grelha);
}

fn metricas_recuo() -> f32 {
    pp_ui::tema::metricas::RECUO_ARVORE
}

fn menu_estatico(ui: &mut Ui, c: &Cores) {
    egui::Frame::new()
        .fill(c.popup_bg)
        .stroke(Stroke::new(1.0, c.popup_border))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(4, 4))
        .show(ui, |ui| {
            ui.set_width(220.0);
            let itens = [
                ("Abrir…", "Ctrl+O", Estado::Normal),
                ("Guardar", "Ctrl+S", Estado::Sobre),
                ("Anular", "Ctrl+Z", Estado::Premido),
                ("Refazer", "Ctrl+Y", Estado::Inativo),
            ];
            for (i, (n, atalho, estado)) in itens.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
                ct::pintar_item(ui.painter(), rect, n, false, *estado, c);
                let cor = if *estado == Estado::Inativo { c.text_disabled } else { c.text_secondary };
                ui.painter().text(
                    rect.right_center() - vec2(10.0, 0.0),
                    Align2::RIGHT_CENTER,
                    *atalho,
                    fonte(12.0),
                    cor,
                );
                if i == 1 {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
                    ui.painter().line_segment(
                        [r.left_center() + vec2(2.0, 0.0), r.right_center() - vec2(2.0, 0.0)],
                        Stroke::new(1.0, c.menu_separator),
                    );
                }
            }
        });
}

fn pagina_icones(ui: &mut Ui) {
    let c = *Cores::do_ui(ui);
    titulo(ui, "Os nove ícones (contornos SVG desenhados pelo leitor e rasterizador próprios)");
    let ctx = ui.ctx().clone();
    egui::Grid::new("icones").spacing(vec2(14.0, 8.0)).show(ui, |ui| {
        ui.label("");
        for (n, _, _) in [("Ativo 16", 0, 0), ("Inativo 16", 0, 0), ("Ativo 32", 0, 0), ("Inativo 32", 0, 0)] {
            rotulo(ui, n);
        }
        rotulo(ui, "Ampliado 4x (32 px, ativo)");
        ui.end_row();
        for i in Icone::TODOS {
            ui.label(RichText::new(i.nome()).font(fonte(12.0)));
            for (lado, ativo) in [(16, true), (16, false), (32, true), (32, false)] {
                let t = icones::textura(&ctx, i, ui.visuals().dark_mode, ativo, lado);
                ui.add(egui::Image::new((t.id(), vec2(lado as f32, lado as f32))));
            }
            let t = icones::textura(&ctx, i, ui.visuals().dark_mode, true, 32);
            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().rect_filled(rect, 4.0, c.input_bg);
            ui.painter().image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new("As cores dos cinco ícones de linha são as do conversor C# (âmbar, azul, roxo, vermelho); as dos quatro ícones de mensagem vêm do tema (AccentText, WarningAccent, ErrorForeground). Desativado = 35 % de opacidade.").font(fonte(11.0)).color(c.text_secondary));
}

impl eframe::App for Galeria {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let c = *Cores::do_ui(ui);
        egui::Frame::new().fill(c.chrome_bg).inner_margin(16).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("pp-ui: galeria do tema Semi").font(fonte_negrito(tipografia::CABECALHO)));
                ui.add_space(16.0);
                for (m, nome) in [(Modo::Claro, "Claro"), (Modo::Escuro, "Escuro"), (Modo::Sistema, "Sistema")] {
                    if ct::botao_opcao(ui, self.modo == m, nome).clicked() {
                        self.modo = m;
                        pp_ui::aplicar(ui.ctx(), m);
                    }
                }
            });
            let mut p = self.pagina;
            let nomes: Vec<&str> = PAGINAS.iter().map(|p| p.1).collect();
            ct::separadores(ui, &mut p, &nomes);
            self.pagina = p;
            ui.add_space(6.0);
            match PAGINAS[self.pagina].0 {
                "tipografia" => pagina_tipografia(ui),
                "botoes" => pagina_botoes(ui, self),
                "campos" => pagina_campos(ui, self),
                _ => pagina_icones(ui),
            }
        });
        if self.primeira {
            self.primeira = false;
            if let Some(f) = &self.metricas {
                let _ = std::fs::write(f, format!("first_map_frame_ms={}\n", self.inicio.elapsed().as_millis()));
            }
        }
    }
}

fn main() -> eframe::Result {
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1060.0, 700.0]).with_title("pp-ui galeria"),
        ..Default::default()
    };
    eframe::run_native("pp-ui galeria", opcoes, Box::new(|cc| Ok(Box::new(Galeria::novo(cc)))))
}
