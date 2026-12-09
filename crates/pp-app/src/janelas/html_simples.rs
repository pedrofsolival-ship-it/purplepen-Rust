//! A small viewer of the HTML of the reports (headings, paragraphs, lists and tables), for the places where the C# program
//! has a web view (`TeamVariationsDialog`, and the report dialog of batch 5.5e). It does not run scripts or style sheets:
//! it shows the text of the body with its structure.

use egui::{RichText, ScrollArea, Ui};

/// A block of the report.
#[derive(Debug, Clone, PartialEq)]
pub enum Bloco {
    /// `h1` to `h6` (the level and the text).
    Titulo(u8, String),
    /// `p`, `div` or a loose text.
    Paragrafo(String),
    /// `li`.
    Item(String),
    /// `table`: the rows, each cell with its text and whether it is a header cell (`th`).
    Tabela(Vec<Vec<(String, bool)>>),
}

/// Decodes the entities that the reports use (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&nbsp;`, `&#N;`, `&#xH;`).
pub fn decodificar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find('&') {
        saida.push_str(&resto[..i]);
        resto = &resto[i..];
        let fim = resto.find(';').filter(|f| *f <= 10);
        let Some(f) = fim else {
            saida.push('&');
            resto = &resto[1..];
            continue;
        };
        let nome = &resto[1..f];
        let c = match nome {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => nome
                .strip_prefix("#x")
                .or_else(|| nome.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| nome.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                saida.push(c);
                resto = &resto[f + 1..];
            }
            None => {
                saida.push('&');
                resto = &resto[1..];
            }
        }
    }
    saida.push_str(resto);
    saida
}

fn compactar(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads the HTML into blocks.
pub fn blocos(html: &str) -> Vec<Bloco> {
    let mut saida = Vec::new();
    let mut texto = String::new();
    let mut tabela: Option<Vec<Vec<(String, bool)>>> = None;
    let mut linha: Vec<(String, bool)> = Vec::new();
    let mut celula: Option<(String, bool)> = None;
    let mut ignorar: Option<String> = None;
    let mut resto = html;
    let esvaziar = |texto: &mut String, saida: &mut Vec<Bloco>| {
        let t = compactar(&decodificar(texto));
        if !t.is_empty() {
            saida.push(Bloco::Paragrafo(t));
        }
        texto.clear();
    };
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
        let tag = &resto[1..f];
        resto = &resto[f + 1..];
        let fecha = tag.starts_with('/');
        let nome: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if let Some(alvo) = &ignorar {
            if fecha && nome == *alvo {
                ignorar = None;
            }
            continue;
        }
        match (nome.as_str(), fecha) {
            ("style" | "script" | "head" | "title", false) => {
                esvaziar(&mut texto, &mut saida);
                ignorar = Some(nome);
            }
            ("br", _) => texto.push('\n'),
            ("table", false) => {
                esvaziar(&mut texto, &mut saida);
                tabela = Some(Vec::new());
            }
            ("table", true) => {
                if let Some(t) = tabela.take() {
                    saida.push(Bloco::Tabela(t));
                }
            }
            ("tr", false) => linha.clear(),
            ("tr", true) => {
                if let Some(t) = tabela.as_mut() {
                    t.push(std::mem::take(&mut linha));
                }
            }
            ("td" | "th", false) => {
                texto.clear();
                celula = Some((String::new(), nome == "th"));
            }
            ("td" | "th", true) => {
                if let Some((_, cab)) = celula.take() {
                    linha.push((compactar(&decodificar(&texto)), cab));
                    texto.clear();
                }
            }
            ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", false) => esvaziar(&mut texto, &mut saida),
            ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", true) => {
                let t = compactar(&decodificar(&texto));
                texto.clear();
                if !t.is_empty() {
                    saida.push(Bloco::Titulo(nome[1..].parse().unwrap_or(1), t));
                }
            }
            ("li", true) => {
                let t = compactar(&decodificar(&texto));
                texto.clear();
                if !t.is_empty() {
                    saida.push(Bloco::Item(t));
                }
            }
            ("p" | "div" | "ul" | "ol" | "li", _) if celula.is_none() => esvaziar(&mut texto, &mut saida),
            _ => {}
        }
    }
    esvaziar(&mut texto, &mut saida);
    saida
}

/// Draws the report in a scroll area of the given height.
pub fn desenhar(ui: &mut Ui, sal: &str, html: &str, altura: f32) {
    ScrollArea::both().id_salt(sal).max_height(altura).min_scrolled_height(altura).auto_shrink([false, false]).show(
        ui,
        |ui| {
            for (n, bloco) in blocos(html).iter().enumerate() {
                match bloco {
                    Bloco::Titulo(nivel, t) => {
                        let tamanho = match nivel {
                            1 => 20.0,
                            2 => 17.0,
                            _ => 15.0,
                        };
                        ui.label(RichText::new(t).strong().size(tamanho));
                        ui.add_space(4.0);
                    }
                    Bloco::Paragrafo(t) => {
                        ui.label(t);
                        ui.add_space(4.0);
                    }
                    Bloco::Item(t) => {
                        ui.label(format!("\u{2022} {t}"));
                    }
                    Bloco::Tabela(linhas) => {
                        egui::Grid::new(("relatorio", sal, n)).striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                            for linha in linhas {
                                for (t, cab) in linha {
                                    if *cab {
                                        ui.label(RichText::new(t).strong());
                                    } else {
                                        ui.label(t);
                                    }
                                }
                                ui.end_row();
                            }
                        });
                        ui.add_space(6.0);
                    }
                }
            }
        },
    );
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_titulos_paragrafos_e_tabelas() {
        let html = "<html><head><style>p{}</style><title>x</title></head><body><h1>Relay &amp; Teams</h1>\
                    <p>Um   texto<br>com quebra &lt;ok&gt;</p><table><tr><th></th><th>Leg 1</th></tr>\
                    <tr><td>Team 1</td><td class=\"a\">ABC</td></tr></table></body></html>";
        let b = blocos(html);
        assert_eq!(Bloco::Titulo(1, "Relay & Teams".to_string()), b[0]);
        assert_eq!(Bloco::Paragrafo("Um texto com quebra <ok>".to_string()), b[1]);
        let Bloco::Tabela(linhas) = &b[2] else { panic!("table") };
        assert_eq!(2, linhas.len());
        assert_eq!(vec![("Team 1".to_string(), false), ("ABC".to_string(), false)], linhas[1]);
        assert!(linhas[0][1].1, "th is a header cell");
        assert_eq!(3, b.len());
    }

    #[test]
    fn as_entidades_numericas_e_o_ecra_vazio() {
        assert_eq!("A\u{e9}B", decodificar("A&#233;B"));
        assert_eq!("A\u{e9}B", decodificar("A&#xE9;B"));
        assert_eq!("a & b", decodificar("a & b"));
        assert!(blocos("").is_empty());
    }
}
