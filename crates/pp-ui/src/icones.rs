//! The nine icons of the application: the five line icons of the main window (`VectorIconConverter.cs`: open, save,
//! undo, redo, delete) and the four filled icons of the message box (`MessageBoxDialog.axaml.cs`: information, warning,
//! error, question). The outlines are SVG path data on a 24 x 24 grid, drawn here by the own reader and rasterizer into
//! premultiplied bitmaps (as the C# code does), which egui shows as textures.

use crate::raster::{self, Regra};
use crate::svg_path;
use egui::{ColorImage, Context, Image, Response, TextureHandle, TextureOptions, Ui, Vec2};

/// Side of the design grid.
const GRELHA: f64 = 24.0;
/// Stroke width of the line icons, on the grid.
const LARGURA_TRACO: f64 = 1.75;
/// Opacity (0x59) of a disabled line icon.
const ALFA_INATIVO: u8 = 0x59;

/// The outlines of every icon (`name`, path data strings), verbatim from the C# sources.
pub const CONTORNOS: &[(&str, &[&str])] = &[
    (
        "abrir",
        &["M3,7 A2,2 0 0 1 5,5 L9,5 L11,7 L19,7 A2,2 0 0 1 21,9 L21,17 A2,2 0 0 1 19,19 L5,19 A2,2 0 0 1 3,17 Z"],
    ),
    (
        "guardar",
        &[
            "M5,3 L15,3 L21,9 L21,19 A2,2 0 0 1 19,21 L5,21 A2,2 0 0 1 3,19 L3,5 A2,2 0 0 1 5,3 Z",
            "M7,3 L7,8 L14,8 L14,3",
            "M7,21 L7,14 L17,14 L17,21",
        ],
    ),
    ("anular", &["M9,5 L4,10 L9,15", "M4,10 L14,10 A5,5 0 0 1 14,20 L10,20"]),
    ("refazer", &["M15,5 L20,10 L15,15", "M20,10 L10,10 A5,5 0 0 0 10,20 L14,20"]),
    ("eliminar", &["M6,6 L18,18", "M18,6 L6,18"]),
    (
        "informacao",
        &[
            "M12,2A10,10 0 0,1 22,12A10,10 0 0,1 12,22A10,10 0 0,1 2,12A10,10 0 0,1 12,2M13,17V11H11V17H13M13,9V7H11V9H13Z",
        ],
    ),
    ("aviso", &["M1,21H23L12,2L1,21M13,18H11V16H13V18M13,14H11V10H13V14Z"]),
    (
        "erro",
        &[
            "M12,2A10,10 0 0,1 22,12A10,10 0 0,1 12,22A10,10 0 0,1 2,12A10,10 0 0,1 12,2M13,13V7H11V13H13M13,17V15H11V17H13Z",
        ],
    ),
    (
        "pergunta",
        &[
            "M12,2C17.52,2 22,6.48 22,12C22,17.52 17.52,22 12,22C6.48,22 2,17.52 2,12C2,6.48 6.48,2 12,2ZM12,15.5C11.45,15.5 11,15.95 11,16.5C11,17.05 11.45,17.5 12,17.5C12.55,17.5 13,17.05 13,16.5C13,15.95 12.55,15.5 12,15.5ZM12,5.5C9.72,5.5 8,7.22 8,9.5H9.5C9.5,8.12 10.62,7 12,7C13.38,7 14.5,8.12 14.5,9.5C14.5,10.46 13.97,11.31 13.14,11.72L12.84,11.86C11.79,12.33 11.25,13.3 11.25,14.5H12.75C12.75,13.67 13.1,13.22 13.73,12.9L14.03,12.77C15.25,12.15 16,10.91 16,9.5C16,7.22 14.28,5.5 12,5.5Z",
        ],
    ),
];

/// One of the nine icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icone {
    /// Open (folder), amber.
    Abrir,
    /// Save (disk), blue.
    Guardar,
    /// Undo, purple.
    Anular,
    /// Redo, purple.
    Refazer,
    /// Delete (cross), red.
    Eliminar,
    /// Message box: information.
    Informacao,
    /// Message box: warning.
    Aviso,
    /// Message box: error.
    Erro,
    /// Message box: question.
    Pergunta,
}

impl Icone {
    /// All the icons, in the order of `CONTORNOS`.
    pub const TODOS: [Icone; 9] = [
        Icone::Abrir,
        Icone::Guardar,
        Icone::Anular,
        Icone::Refazer,
        Icone::Eliminar,
        Icone::Informacao,
        Icone::Aviso,
        Icone::Erro,
        Icone::Pergunta,
    ];

    /// Index in `CONTORNOS`.
    fn indice(self) -> usize {
        Icone::TODOS.iter().position(|i| *i == self).unwrap_or(0)
    }

    /// Name used in file names and in the gallery.
    pub fn nome(self) -> &'static str {
        CONTORNOS[self.indice()].0
    }

    /// True for the line icons (they have a disabled state); false for the filled message icons.
    pub fn e_de_linha(self) -> bool {
        self.indice() < 5
    }

    /// Color `(r, g, b)` for the mode: the accent of each line icon (`iconColors` of the C# converter) or the theme
    /// color of the message icon (`AccentText`, `WarningAccent`, `ErrorForeground`).
    pub fn cor(self, escuro: bool) -> [u8; 3] {
        let (claro, esc) = match self {
            Icone::Abrir => ([0xD9, 0x8E, 0x04], [0xF5, 0xB9, 0x42]),
            Icone::Guardar => ([0x25, 0x63, 0xEB], [0x6C, 0xA6, 0xFF]),
            Icone::Anular | Icone::Refazer => ([0x7C, 0x3A, 0xED], [0xB4, 0x8C, 0xFF]),
            Icone::Eliminar => ([0xDC, 0x26, 0x26], [0xFF, 0x6B, 0x6B]),
            Icone::Informacao | Icone::Pergunta => return crate::tema::token_rgb(escuro, "AccentText"),
            Icone::Aviso => return crate::tema::token_rgb(escuro, "WarningAccent"),
            Icone::Erro => return crate::tema::token_rgb(escuro, "ErrorForeground"),
        };
        if escuro { esc } else { claro }
    }
}

/// A premultiplied RGBA bitmap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imagem {
    /// Width in pixels.
    pub largura: usize,
    /// Height in pixels.
    pub altura: usize,
    /// Premultiplied pixels `[r, g, b, a]`, row by row.
    pub pixels: Vec<[u8; 4]>,
}

/// Draws an icon into a `px x px` bitmap (`ativo` false gives the faded line icons; the message icons ignore it).
pub fn rasterizar(icone: Icone, escuro: bool, ativo: bool, px: usize) -> Imagem {
    let escala = px as f64 / GRELHA;
    let [r, g, b] = icone.cor(escuro);
    let alfa_cor = if icone.e_de_linha() && !ativo { ALFA_INATIVO } else { 255 };
    let mut pixels = vec![[0u8; 4]; px * px];
    // One draw call per path string, composited source-over like the C# code (`canvas.DrawPath` per path), so that
    // overlapping strokes of the same icon blend twice there and here.
    for d in CONTORNOS[icone.indice()].1 {
        let caminhos = svg_path::ler_para_pixels(d, escala).unwrap_or_default();
        let cobertura = if icone.e_de_linha() {
            raster::cobertura(&raster::contorno_do_traco(&caminhos, LARGURA_TRACO, escala), px, px, Regra::NaoZero)
        } else {
            raster::cobertura(&raster::contorno_do_preenchimento(&caminhos, escala), px, px, Regra::ParImpar)
        };
        for (destino, c) in pixels.iter_mut().zip(&cobertura) {
            let a = (alfa_cor as f32 * c).round();
            let src = [r, g, b].map(|v| (v as f32 * a / 255.0).round());
            let resto = 1.0 - a / 255.0;
            for k in 0..3 {
                destino[k] = (src[k] + destino[k] as f32 * resto).round().min(255.0) as u8;
            }
            destino[3] = (a + destino[3] as f32 * resto).round().min(255.0) as u8;
        }
    }
    Imagem { largura: px, altura: px, pixels }
}

/// The texture of an icon, cached in the context by `(icon, mode, state, pixels)`.
pub fn textura(ctx: &Context, icone: Icone, escuro: bool, ativo: bool, px: usize) -> TextureHandle {
    type Chave = (Icone, bool, bool, usize);
    let id = egui::Id::unique("pp-ui-icones");
    let chave: Chave = (icone, escuro, ativo, px);
    let existente = ctx.data(|d| d.get_temp::<std::sync::Arc<std::collections::HashMap<Chave, TextureHandle>>>(id));
    if let Some(t) = existente.as_ref().and_then(|m| m.get(&chave)) {
        return t.clone();
    }
    let img = rasterizar(icone, escuro, ativo, px);
    let bytes: Vec<u8> = img.pixels.iter().flatten().copied().collect();
    let cor = ColorImage::from_rgba_premultiplied([px, px], &bytes);
    let tex = ctx.load_texture(format!("icone-{}-{escuro}-{ativo}-{px}", icone.nome()), cor, TextureOptions::LINEAR);
    let mut novo = existente.map(|m| (*m).clone()).unwrap_or_default();
    novo.insert(chave, tex.clone());
    ctx.data_mut(|d| d.insert_temp(id, std::sync::Arc::new(novo)));
    tex
}

/// Shows an icon with a logical side `lado` (16 for menus and toolbar), rasterized at the native pixel size of the
/// screen. The mode comes from the visuals; `ativo` false fades the line icons.
pub fn mostrar(ui: &mut Ui, icone: Icone, lado: f32, ativo: bool) -> Response {
    let px = (lado * ui.ctx().pixels_per_point()).round().max(1.0) as usize;
    let tex = textura(ui.ctx(), icone, ui.visuals().dark_mode, ativo, px);
    ui.add(Image::new((tex.id(), Vec2::splat(lado))))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nove_icones_com_nomes_distintos_e_so_cinco_de_linha() {
        let nomes: std::collections::HashSet<_> = Icone::TODOS.iter().map(|i| i.nome()).collect();
        assert_eq!(nomes.len(), 9);
        assert_eq!(Icone::TODOS.iter().filter(|i| i.e_de_linha()).count(), 5);
    }

    #[test]
    fn icone_inativo_tem_menos_opacidade_e_forma_igual() {
        let a = rasterizar(Icone::Abrir, false, true, 32);
        let i = rasterizar(Icone::Abrir, false, false, 32);
        let max_a = a.pixels.iter().map(|p| p[3]).max().unwrap_or(0);
        let max_i = i.pixels.iter().map(|p| p[3]).max().unwrap_or(0);
        assert_eq!(max_a, 255);
        assert_eq!(max_i, ALFA_INATIVO);
        assert!(a.pixels.iter().zip(&i.pixels).all(|(x, y)| (y[3] as f32) <= x[3] as f32 * 0.35 + 1.0));
    }

    /// Compares the bitmaps with the C# oracle (`rust/reference/IconTests`, files in `out-fase5/icons/csharp`): the share
    /// of pixels with a premultiplied channel more than 16/255 away must stay under 2 % (rule D21, smoothed drawing), for
    /// all 56 bitmaps.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn icones_contra_o_oraculo_csharp() {
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/out-fase5/icons/csharp");
        let (mut casos, mut pior, mut pior_max) = (0, 0.0f64, 0u8);
        for i in Icone::TODOS {
            for escuro in [false, true] {
                for ativo in [true, false] {
                    if !i.e_de_linha() && !ativo {
                        continue;
                    }
                    for px in [16usize, 32] {
                        let nome = format!(
                            "{}_{}_{}_{px}.rgba",
                            i.nome(),
                            if escuro { "dark" } else { "light" },
                            if ativo { "on" } else { "off" }
                        );
                        let oraculo =
                            std::fs::read(pasta.join(&nome)).unwrap_or_else(|e| panic!("oraculo {nome}: {e}"));
                        assert_eq!(oraculo.len(), px * px * 4, "{nome}");
                        let img = rasterizar(i, escuro, ativo, px);
                        let mut acima = 0;
                        let mut maximo = 0u8;
                        for (k, p) in img.pixels.iter().enumerate() {
                            let d = (0..4).map(|c| p[c].abs_diff(oraculo[k * 4 + c])).max().unwrap_or(0);
                            maximo = maximo.max(d);
                            if d > 16 {
                                acima += 1;
                            }
                        }
                        let parte = acima as f64 / (px * px) as f64;
                        eprintln!(
                            "{nome}: {acima} pixels acima de 16/255 ({:.2} %), diferenca maxima {maximo}",
                            parte * 100.0
                        );
                        assert!(parte < 0.02, "{nome}: {:.2} % acima de 16/255", parte * 100.0);
                        casos += 1;
                        pior = pior.max(parte);
                        pior_max = pior_max.max(maximo);
                    }
                }
            }
        }
        eprintln!("{casos} casos, pior parte {:.2} %, pior diferenca {pior_max}", pior * 100.0);
        assert_eq!(casos, 56);
    }
}

#[cfg(test)]
mod pagina {
    use super::*;

    fn base64(b: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in b.chunks(3) {
            let n = (u32::from(c[0]) << 16)
                | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
                | u32::from(*c.get(2).unwrap_or(&0));
            for k in 0..4 {
                if k <= c.len() {
                    s.push(T[((n >> (18 - 6 * k)) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }

    /// Writes `rust/reference/out-fase5/g5-tema/icones.js` (C# and Rust bitmaps of the nine icons, for the gallery page).
    /// Run with `cargo test -p pp-ui gerar_dados_da_pagina -- --ignored`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn gerar_dados_da_pagina() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/out-fase5");
        let mut js = String::from("window.ICONES = [\n");
        for i in Icone::TODOS {
            for escuro in [false, true] {
                for ativo in [true, false] {
                    if !i.e_de_linha() && !ativo {
                        continue;
                    }
                    for px in [16usize, 32] {
                        let nome = format!(
                            "{}_{}_{}_{px}",
                            i.nome(),
                            if escuro { "dark" } else { "light" },
                            if ativo { "on" } else { "off" }
                        );
                        let o =
                            std::fs::read(raiz.join("icons/csharp").join(format!("{nome}.rgba"))).unwrap_or_default();
                        let r: Vec<u8> = rasterizar(i, escuro, ativo, px).pixels.iter().flatten().copied().collect();
                        js.push_str(&format!(
                            "{{n:\"{nome}\",px:{px},cs:\"{}\",rs:\"{}\"}},\n",
                            base64(&o),
                            base64(&r)
                        ));
                    }
                }
            }
        }
        js.push_str("];\n");
        let _ = std::fs::create_dir_all(raiz.join("g5-tema"));
        assert!(std::fs::write(raiz.join("g5-tema/icones.js"), js).is_ok());
    }
}
