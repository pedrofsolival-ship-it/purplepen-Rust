//! The reports as native egui tables (batch 5.5e, decision A3/P17). The core makes each report as the text of an HTML
//! body, as the C# `Reports` does; here the body is read into a model of blocks (headings, paragraphs with styled text and
//! tables with their cells) that the views draw with egui, without any web view. The texts of the cells are those of the
//! HTML (entities decoded, runs of spaces collapsed as a browser does, no-break spaces kept), the alignment comes from the
//! classes of the cells (`rightalign`, `leftalign`), the header cells are bold with a rule under them, the rows of class
//! `tablerule` have a grey rule under them and the rows of class `summaryrow` are in italics (the style sheet of
//! `ReportDialog.axaml.cs`). [`documento_html`] and [`imprimir`] make the document that the print command opens in the
//! browser (the C# prints from the web view).

use super::html_simples::decodificar;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, vec2};

/// A run of text with its effects (`strong`, `em`, `u` and `strike` of `Reports.WriteStyledText`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trecho {
    /// The text, with the entities decoded.
    pub texto: String,
    /// `strong` or `b`.
    pub negrito: bool,
    /// `em` or `i`.
    pub italico: bool,
    /// `u`.
    pub sublinhado: bool,
    /// `strike` or `s`.
    pub riscado: bool,
}

/// A cell of a table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Celula {
    /// The runs of text of the cell.
    pub trechos: Vec<Trecho>,
    /// `th`.
    pub cabecalho: bool,
    /// The class `rightalign`.
    pub direita: bool,
    /// The `colspan` (at least 1).
    pub colunas: usize,
    /// The class `tablerule` (a rule under the cell).
    pub regra: bool,
}

impl Celula {
    /// The text of the cell, as the browser would show it.
    pub fn texto(&self) -> String {
        self.trechos.iter().map(|t| t.texto.as_str()).collect()
    }
}

/// A row of a table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Linha {
    /// The cells.
    pub celulas: Vec<Celula>,
    /// The class `summaryrow` (italics).
    pub resumo: bool,
}

/// A block of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bloco {
    /// `h1` to `h6` (the level and the text).
    Titulo(u8, Vec<Trecho>),
    /// `p`, `div` or a loose text.
    Paragrafo(Vec<Trecho>),
    /// `table`.
    Tabela(Vec<Linha>),
}

/// A report read from the HTML.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Relatorio {
    /// The blocks, in order.
    pub blocos: Vec<Bloco>,
}

impl Relatorio {
    /// The texts of the cells of each table, row by row (a cell with a `colspan` counts once).
    pub fn tabelas(&self) -> Vec<Vec<Vec<String>>> {
        self.blocos
            .iter()
            .filter_map(|b| match b {
                Bloco::Tabela(linhas) => {
                    Some(linhas.iter().map(|l| l.celulas.iter().map(Celula::texto).collect()).collect())
                }
                _ => None,
            })
            .collect()
    }

    /// Every text of the report in the order that it is drawn: titles, paragraphs and cells (the empty ones left out).
    pub fn textos(&self) -> Vec<String> {
        let mut saida = Vec::new();
        for bloco in &self.blocos {
            match bloco {
                Bloco::Titulo(_, t) | Bloco::Paragrafo(t) => saida.push(t.iter().map(|x| x.texto.as_str()).collect()),
                Bloco::Tabela(linhas) => {
                    saida.extend(linhas.iter().flat_map(|l| l.celulas.iter().map(Celula::texto)));
                }
            }
        }
        saida.retain(|t: &String| !t.is_empty());
        saida
    }
}

/// A tag read from the HTML.
#[derive(Clone)]
struct Etiqueta {
    nome: String,
    fecha: bool,
    classe: String,
    colunas: usize,
}

fn ler_etiqueta(texto: &str) -> Etiqueta {
    let fecha = texto.starts_with('/');
    let nome = texto
        .trim_start_matches('/')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    Etiqueta { nome, fecha, classe: atributo(texto, "class").unwrap_or_default(), colunas: colunas(texto) }
}

/// The value of an attribute (`name="value"` or `name='value'`).
fn atributo(etiqueta: &str, nome: &str) -> Option<String> {
    let minusculas = etiqueta.to_ascii_lowercase();
    let mut de = 0;
    while let Some(i) = minusculas[de..].find(nome) {
        let inicio = de + i;
        let antes_ok = inicio == 0 || !minusculas.as_bytes()[inicio - 1].is_ascii_alphanumeric();
        let resto = etiqueta[inicio + nome.len()..].trim_start();
        if antes_ok && let Some(valor) = resto.strip_prefix('=') {
            let valor = valor.trim_start();
            let aspa = valor.chars().next().filter(|c| *c == '"' || *c == '\'');
            return Some(match aspa {
                Some(a) => valor[1..].split(a).next().unwrap_or("").to_string(),
                None => valor.split(|c: char| c.is_ascii_whitespace() || c == '/').next().unwrap_or("").to_string(),
            });
        }
        de = inicio + nome.len();
    }
    None
}

fn colunas(etiqueta: &str) -> usize {
    atributo(etiqueta, "colspan").and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| *n >= 1).unwrap_or(1)
}

/// Collapses the runs of white space of a text to one space, as a browser does. Only the ASCII white space counts: the
/// no-break space (`&#160;`) is kept, because the reports use it to indent the variations.
fn compactar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut espaco = false;
    for c in texto.chars() {
        if matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{c}') {
            espaco = true;
        } else {
            if espaco {
                saida.push(' ');
                espaco = false;
            }
            saida.push(c);
        }
    }
    if espaco {
        saida.push(' ');
    }
    saida
}

/// Joins the runs of a block or cell: collapses the spaces across the runs and trims the ends.
fn fechar(trechos: &mut Vec<Trecho>) -> Vec<Trecho> {
    let mut saida: Vec<Trecho> = Vec::new();
    let mut anterior_espaco = true;
    for mut t in std::mem::take(trechos) {
        let mut texto = compactar(&t.texto);
        if anterior_espaco && texto.starts_with(' ') {
            texto.remove(0);
        }
        if texto.is_empty() {
            continue;
        }
        anterior_espaco = texto.ends_with(' ');
        t.texto = texto;
        saida.push(t);
    }
    if let Some(ultimo) = saida.last_mut() {
        if ultimo.texto.ends_with(' ') {
            ultimo.texto.pop();
        }
        if ultimo.texto.is_empty() {
            saida.pop();
        }
    }
    saida
}

/// Reads the body of a report (the text between `<body>` and `</body>`, or a whole document) into blocks.
#[allow(unused_assignments)] // the macro that ends a block also clears the level, which the last call does not read
pub fn ler(html: &str) -> Relatorio {
    let mut saida: Vec<Bloco> = Vec::new();
    let mut atuais: Vec<Trecho> = Vec::new();
    let mut tabela: Option<Vec<Linha>> = None;
    let mut linha: Option<Linha> = None;
    let mut celula: Option<Celula> = None;
    let mut bloco: Option<u8> = None; // the level of the open title; 0 is a paragraph
    let (mut negrito, mut italico, mut sublinhado, mut riscado) = (0u32, 0u32, 0u32, 0u32);
    let mut ignorar: Option<String> = None;
    let mut resto = html;
    let mut texto = String::new();

    // Moves the text read so far into a run with the current effects.
    macro_rules! descarregar {
        () => {
            if !texto.is_empty() {
                atuais.push(Trecho {
                    texto: decodificar(&std::mem::take(&mut texto)),
                    negrito: negrito > 0,
                    italico: italico > 0,
                    sublinhado: sublinhado > 0,
                    riscado: riscado > 0,
                });
            }
        };
    }
    // Ends the open title or paragraph (or the loose text) and starts a block.
    macro_rules! fechar_bloco {
        () => {
            descarregar!();
            if celula.is_none() {
                let trechos = fechar(&mut atuais);
                if !trechos.is_empty() {
                    saida.push(match bloco {
                        Some(n) if n > 0 => Bloco::Titulo(n, trechos),
                        _ => Bloco::Paragrafo(trechos),
                    });
                }
                bloco = None;
            }
        };
    }

    while !resto.is_empty() {
        let Some(i) = resto.find('<') else {
            if ignorar.is_none() {
                texto.push_str(resto);
            }
            break;
        };
        if ignorar.is_none() {
            texto.push_str(&resto[..i]);
        }
        resto = &resto[i..];
        if let Some(c) = resto.strip_prefix("<!--") {
            resto = c.find("-->").map_or("", |f| &c[f + 3..]);
            continue;
        }
        let Some(f) = resto.find('>') else { break };
        let bruto = &resto[1..f];
        let etiqueta = ler_etiqueta(bruto);
        let vazia = bruto.trim_end().ends_with('/') && !etiqueta.fecha;
        resto = &resto[f + 1..];
        let mut passos = vec![etiqueta.clone()];
        if vazia {
            passos.push(Etiqueta { fecha: true, ..etiqueta });
        }
        for etiqueta in passos {
            if let Some(alvo) = &ignorar {
                if etiqueta.fecha && etiqueta.nome == *alvo {
                    ignorar = None;
                }
                continue;
            }
            let abre = !etiqueta.fecha;
            match etiqueta.nome.as_str() {
                "style" | "script" | "head" | "title" if abre => {
                    fechar_bloco!();
                    ignorar = Some(etiqueta.nome);
                }
                "br" => texto.push('\n'),
                "strong" | "b" => {
                    descarregar!();
                    negrito = if abre { negrito + 1 } else { negrito.saturating_sub(1) };
                }
                "em" | "i" => {
                    descarregar!();
                    italico = if abre { italico + 1 } else { italico.saturating_sub(1) };
                }
                "u" => {
                    descarregar!();
                    sublinhado = if abre { sublinhado + 1 } else { sublinhado.saturating_sub(1) };
                }
                "strike" | "s" | "del" => {
                    descarregar!();
                    riscado = if abre { riscado + 1 } else { riscado.saturating_sub(1) };
                }
                "table" => {
                    fechar_bloco!();
                    if abre {
                        tabela = Some(Vec::new());
                    } else if let Some(t) = tabela.take() {
                        saida.push(Bloco::Tabela(t));
                    }
                }
                "tr" if abre => {
                    linha = Some(Linha { celulas: Vec::new(), resumo: etiqueta.classe.contains("summaryrow") });
                }
                "tr" => {
                    if let (Some(t), Some(l)) = (tabela.as_mut(), linha.take()) {
                        t.push(l);
                    }
                }
                "td" | "th" if abre => {
                    atuais.clear();
                    texto.clear();
                    celula = Some(Celula {
                        trechos: Vec::new(),
                        cabecalho: etiqueta.nome == "th",
                        direita: etiqueta.classe.split_whitespace().any(|c| c == "rightalign"),
                        colunas: etiqueta.colunas,
                        regra: etiqueta.classe.split_whitespace().any(|c| c == "tablerule"),
                    });
                }
                "td" | "th" => {
                    descarregar!();
                    if let Some(mut c) = celula.take() {
                        c.trechos = fechar(&mut atuais);
                        if let Some(l) = linha.as_mut() {
                            l.celulas.push(c);
                        }
                    }
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    fechar_bloco!();
                    if abre {
                        bloco = etiqueta.nome[1..].parse().ok();
                    }
                }
                "p" | "div" | "ul" | "ol" | "li" if celula.is_none() => {
                    fechar_bloco!();
                    if abre {
                        bloco = Some(0);
                    }
                }
                _ => {}
            }
        }
    }
    descarregar!();
    fechar_bloco!();
    Relatorio { blocos: saida }
}

const FAMILIA_TAMANHO: f32 = 14.0;
/// The space on each side of a column (`leftcol`, `rightcol` and `middlecol` pad 7 pt between the columns).
const MARGEM_COLUNA: f32 = 9.0;
const MARGEM_LINHA: f32 = 3.0;

fn formato(ui: &Ui, trecho: &Trecho, tamanho: f32, forcar_negrito: bool, forcar_italico: bool) -> TextFormat {
    let visuals = ui.visuals();
    let cor = if trecho.negrito || forcar_negrito { visuals.strong_text_color() } else { visuals.text_color() };
    let traco = Stroke::new(1.0, cor);
    TextFormat {
        font_id: FontId::proportional(tamanho),
        color: cor,
        italics: trecho.italico || forcar_italico,
        underline: if trecho.sublinhado { traco } else { Stroke::NONE },
        strikethrough: if trecho.riscado { traco } else { Stroke::NONE },
        ..TextFormat::default()
    }
}

fn trabalho(ui: &Ui, trechos: &[Trecho], tamanho: f32, negrito: bool, italico: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    for t in trechos {
        job.append(&t.texto, 0.0, formato(ui, t, tamanho, negrito, italico));
    }
    job
}

/// Draws a table (the widths of the columns come from the widest cell of each).
fn tabela(ui: &mut Ui, linhas: &[Linha]) {
    let colunas = linhas.iter().map(|l| l.celulas.iter().map(|c| c.colunas).sum::<usize>()).max().unwrap_or(0);
    if colunas == 0 {
        return;
    }
    // The galley of each cell (laid out once).
    let galerias: Vec<Vec<std::sync::Arc<egui::Galley>>> = linhas
        .iter()
        .map(|l| {
            l.celulas
                .iter()
                .map(|c| {
                    let job = trabalho(ui, &c.trechos, FAMILIA_TAMANHO, c.cabecalho, l.resumo);
                    ui.painter().layout_job(job)
                })
                .collect()
        })
        .collect();
    let mut largura = vec![0.0_f32; colunas];
    for (l, g) in linhas.iter().zip(&galerias) {
        let mut col = 0;
        for (c, galeria) in l.celulas.iter().zip(g) {
            if c.colunas == 1 {
                largura[col] = largura[col].max(galeria.size().x);
            }
            col += c.colunas;
        }
    }
    for (l, g) in linhas.iter().zip(&galerias) {
        let mut col = 0;
        for (c, galeria) in l.celulas.iter().zip(g) {
            if c.colunas > 1 {
                let fim = (col + c.colunas).min(colunas);
                let soma: f32 = largura[col..fim].iter().sum();
                let falta = galeria.size().x - soma;
                if falta > 0.0 {
                    largura[fim - 1] += falta;
                }
            }
            col += c.colunas;
        }
    }
    // The summary rows have extra space above (`padding-top: 5pt`).
    let altura_linha = |l: &Linha, g: &[std::sync::Arc<egui::Galley>]| {
        let h = g.iter().map(|x| x.size().y).fold(FAMILIA_TAMANHO, f32::max);
        h + 2.0 * MARGEM_LINHA + if l.resumo { 6.0 } else { 0.0 }
    };
    let alturas: Vec<f32> = linhas.iter().zip(&galerias).map(|(l, g)| altura_linha(l, g)).collect();
    let total_x: f32 = largura.iter().sum::<f32>() + colunas as f32 * 2.0 * MARGEM_COLUNA;
    let total_y: f32 = alturas.iter().sum();
    let (rect, _) = ui.allocate_exact_size(vec2(total_x, total_y), Sense::hover());
    let pintor = ui.painter_at(rect);
    let visivel = ui.clip_rect();
    let cor_texto = ui.visuals().text_color();
    let cor_cinza = Color32::from_gray(0xA0);
    let mut y = rect.top();
    for ((l, g), h) in linhas.iter().zip(&galerias).zip(&alturas) {
        let topo = y;
        y += h;
        if y < visivel.top() || topo > visivel.bottom() {
            continue;
        }
        let mut x = rect.left();
        let mut col = 0;
        for (c, galeria) in l.celulas.iter().zip(g) {
            let fim = (col + c.colunas).min(colunas);
            let larg: f32 = largura[col..fim].iter().sum::<f32>() + (fim - col) as f32 * 2.0 * MARGEM_COLUNA;
            let celula = Rect::from_min_size(Pos2::new(x, topo), vec2(larg, *h));
            let texto_x = if c.direita {
                celula.right() - MARGEM_COLUNA - galeria.size().x
            } else {
                celula.left() + MARGEM_COLUNA
            };
            let texto_y = celula.bottom() - MARGEM_LINHA - galeria.size().y;
            if !c.trechos.is_empty() {
                pintor.galley(Pos2::new(texto_x, texto_y), galeria.clone(), cor_texto);
            }
            if c.cabecalho {
                pintor.hline(celula.x_range(), celula.bottom() - 0.5, Stroke::new(1.0, cor_texto));
            } else if c.regra {
                pintor.hline(celula.x_range(), celula.bottom() - 0.5, Stroke::new(1.0, cor_cinza));
            }
            x += larg;
            col = fim;
        }
    }
}

/// Draws the report in a scroll area of the given height.
pub fn desenhar(ui: &mut Ui, sal: &str, relatorio: &Relatorio, altura: f32) {
    ScrollArea::both().id_salt(sal).max_height(altura).min_scrolled_height(altura).auto_shrink([false, false]).show(
        ui,
        |ui| {
            for bloco in &relatorio.blocos {
                match bloco {
                    Bloco::Titulo(nivel, trechos) => {
                        let tamanho = match nivel {
                            1 => 22.0,
                            2 => 18.0,
                            _ => 16.0,
                        };
                        ui.add_space(4.0);
                        ui.label(trabalho(ui, trechos, tamanho, true, false));
                        ui.add_space(4.0);
                    }
                    Bloco::Paragrafo(trechos) => {
                        ui.label(trabalho(ui, trechos, FAMILIA_TAMANHO, false, false));
                        ui.add_space(4.0);
                    }
                    Bloco::Tabela(linhas) => {
                        tabela(ui, linhas);
                        ui.add_space(6.0);
                    }
                }
            }
        },
    );
}

/// The style sheet of the document that the print command opens (`ReportDialog.HtmlTemplate`).
const MODELO_ESTILOS: &str = "body { font-family: Calibri, Arial, Helvetica, sans-serif; font-size: 12pt; \
background-color: #ffffff; color: #000000; }\n@media print { thead { display: table-header-group; } }\n\
th { font-weight: bold; border-style: none none solid none; border-width: thin thin 1px thin; \
border-bottom-color: #000000; }\nh1 { font-size: 19pt; font-variant: normal; font-weight: bold; }\n\
h2 { font-size: 15pt; }\ntable { border-collapse: collapse; }\n.leftcol { padding-right: 7pt; }\n\
.rightcol { padding-left: 7pt; }\n.middlecol { padding-left: 7pt; padding-right: 7pt; }\n\
.leftalign { text-align:left; }\n.rightalign { text-align:right; }\n\
td.tablerule { border-bottom: 1px solid #A0A0A0; }\ntr.summaryrow td { font-style: italic; padding-top: 5pt; }";

/// The HTML document of a report (`ReportDialog.HtmlTemplate` with the title and the body).
pub fn documento_html(titulo: &str, corpo: &str) -> String {
    let titulo = titulo.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\" />\n\
<title>{titulo} </title>\n<style type=\"text/css\">\n{MODELO_ESTILOS}\n</style>\n</head>\n<body>\n{corpo}\n</body>\n</html>\n"
    )
}

/// Writes the report to a temporary HTML file and opens it in the browser, to be printed from there (the print command
/// of the web view of the C# program). Answers the path of the file, or `None` when it could not be written.
pub fn imprimir(nome_ficheiro: &str, titulo: &str, corpo: &str) -> Option<std::path::PathBuf> {
    let ficheiro = std::env::temp_dir().join(nome_ficheiro);
    std::fs::write(&ficheiro, documento_html(titulo, corpo)).ok()?;
    crate::servicos::abrir_ficheiro(&ficheiro);
    Some(ficheiro)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_celulas_alinhamento_e_estilos() {
        let html = "<h1>Course &amp; Summary</h1>\r\n<p>A <strong>bold</strong> and <em>it</em>  text</p>\r\n\
<table class=\"\">\r\n<thead><tr><th class=\" leftcol leftalign\">Course</th><th class=\" rightcol rightalign\">Length</th></tr></thead>\r\n\
<tbody><tr class=\"summaryrow\"><td colspan=\"2\" class=\" leftcol\">Average</td></tr>\r\n\
<tr><td class=\"tablerule rightalign\">&#160;&#160;A</td><td>1.2 km</td></tr></tbody></table>";
        let r = ler(html);
        assert_eq!(3, r.blocos.len());
        assert!(matches!(&r.blocos[0], Bloco::Titulo(1, t) if t[0].texto == "Course & Summary"));
        let Bloco::Paragrafo(p) = &r.blocos[1] else { panic!("paragraph") };
        assert_eq!(vec!["A ", "bold", " and ", "it", " text"], p.iter().map(|t| t.texto.as_str()).collect::<Vec<_>>());
        assert!(p[1].negrito && p[3].italico && !p[0].negrito);
        let Bloco::Tabela(linhas) = &r.blocos[2] else { panic!("table") };
        assert!(linhas[0].celulas[0].cabecalho && !linhas[0].celulas[0].direita && linhas[0].celulas[1].direita);
        assert!(linhas[1].resumo && 2 == linhas[1].celulas[0].colunas);
        assert_eq!("\u{a0}\u{a0}A", linhas[2].celulas[0].texto());
        assert!(linhas[2].celulas[0].regra && linhas[2].celulas[0].direita);
        assert_eq!(vec![vec![vec!["Course", "Length"], vec!["Average"], vec!["\u{a0}\u{a0}A", "1.2 km"]]], r.tabelas());
    }

    #[test]
    fn ignora_estilos_e_o_vazio() {
        assert!(ler("").blocos.is_empty());
        let r = ler("<html><head><style>p{}</style><title>x</title></head><body><p>one<br/>two</p></body></html>");
        assert_eq!(vec!["one two".to_string()], r.textos());
    }

    #[test]
    fn o_documento_leva_o_titulo_e_o_corpo() {
        let d = documento_html("A & B", "<p>corpo</p>");
        assert!(d.contains("<title>A &amp; B </title>") && d.contains("<p>corpo</p>") && d.contains("rightalign"));
    }
}
