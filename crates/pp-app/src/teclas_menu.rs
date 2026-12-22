//! The access keys of the menus (the `_` of the captions, `AccessText` of Avalonia): Alt and the letter of a menu open
//! it, Alt alone gives the keyboard to the menu bar, and in an open menu the letter of an entry chooses it. The letters
//! are underlined while the keyboard is in use. macOS has no access keys, as in the C#.
//!
//! An entry chosen by its letter gets the focus and an Enter for the time it is drawn ([`Teclas::escolher`]): what
//! follows is what egui does for a button pressed with the keyboard, submenus included.

use egui::containers::menu::MenuState;
use egui::text::{LayoutJob, TextFormat};
use egui::{Context, Event, Id, Key, Modifiers, Popup, Stroke, Ui, WidgetText};

/// The state kept between frames.
#[derive(Debug, Clone, Copy, Default)]
struct Estado {
    /// Alt was held in the last frame.
    alt: bool,
    /// Something else happened while Alt was held: its release does not go to the menu bar.
    usado: bool,
    /// The menu bar has the keyboard (Alt pressed and released).
    barra: bool,
    /// The open menu was opened with the keyboard: its letters are underlined.
    teclado: bool,
}

fn id_estado() -> Id {
    Id::unique("pp-teclas-menu")
}

fn estado(ctx: &Context) -> Estado {
    ctx.data(|d| d.get_temp(id_estado())).unwrap_or_default()
}

fn guardar(ctx: &Context, e: Estado) {
    ctx.data_mut(|d| d.insert_temp(id_estado(), e));
}

/// The menu bar has the keyboard: the arrow keys go through the menus, not to the map.
pub fn na_barra(ctx: &Context) -> bool {
    estado(ctx).barra
}

/// The access key of a caption: the character after the first single `_`, and its position in the text without the
/// markers (`__` is an underscore).
pub fn tecla_de_acesso(titulo: &str) -> Option<(char, usize)> {
    let mut posicao = 0;
    let mut caracteres = titulo.chars();
    while let Some(c) = caracteres.next() {
        if c == '_' {
            match caracteres.next() {
                Some('_') => {}
                Some(tecla) => return Some((tecla, posicao)),
                None => return None,
            }
        }
        posicao += 1;
    }
    None
}

/// The key that chooses an entry: its access key or, without one, the first letter or digit of the caption, as in the
/// menus of Windows (never underlined).
fn tecla_da_entrada(titulo: &str) -> Option<char> {
    tecla_de_acesso(titulo).map(|(c, _)| c).or_else(|| titulo.chars().find(|c| c.is_alphanumeric()))
}

/// Is the event the press of a letter? The letters that are no key of egui (`Ö`, `Ф`) come as text.
fn e_a_letra(evento: &Event, letra: char, alt: bool) -> bool {
    let igual = |t: &str| t.to_lowercase() == letra.to_lowercase().collect::<String>();
    match evento {
        Event::Key { key, pressed: true, modifiers, .. } => {
            let certos = if alt {
                modifiers.matches_exact(Modifiers::ALT)
            } else {
                !modifiers.ctrl && !modifiers.command && !modifiers.mac_cmd
            };
            let nome = key.symbol_or_name();
            certos && nome.chars().count() == 1 && igual(nome)
        }
        Event::Text(t) => !alt && igual(t),
        _ => false,
    }
}

/// The access keys of the entries of one menu, or of the menu bar, in this frame.
pub struct Teclas {
    /// The position, among the entries drawn, of the one chosen by its letter.
    escolhida: Option<usize>,
    /// Several entries have the letter: the chosen one only gets the focus.
    so_foco: bool,
    /// The letters are underlined.
    sublinhar: bool,
}

impl Teclas {
    /// Finds the entry of the letter pressed in this frame, among the captions of the enabled entries that are drawn
    /// (`None` for the others), and takes the press. `com_foco` is the entry that has the focus: with several entries
    /// of the same letter, the next one after it is chosen.
    fn procurar(
        ctx: &Context,
        titulos: &[Option<String>],
        alt: bool,
        com_foco: Option<usize>,
    ) -> (Option<usize>, bool) {
        let teclas: Vec<Option<char>> = titulos.iter().map(|t| t.as_deref().and_then(tecla_da_entrada)).collect();
        ctx.input_mut(|i| {
            let achada = i.events.iter().find_map(|e| teclas.iter().flatten().copied().find(|c| e_a_letra(e, *c, alt)));
            let Some(letra) = achada else { return (None, false) };
            i.events.retain(|e| {
                !e_a_letra(e, letra, alt)
                    && !matches!(e, Event::Text(t) if t.to_lowercase() == letra.to_lowercase().collect::<String>())
            });
            let iguais: Vec<usize> = (0..teclas.len())
                .filter(|n| teclas[*n].is_some_and(|c| c.to_lowercase().eq(letra.to_lowercase())))
                .collect();
            let seguinte = com_foco.and_then(|f| iguais.iter().copied().find(|n| *n > f));
            (seguinte.or(iguais.first().copied()), iguais.len() > 1)
        })
    }

    /// The access keys of the menu bar, before it is drawn. `titulos` as in [`Teclas::procurar`]; `livre` false when
    /// the main window does not take input.
    pub fn da_barra(ctx: &Context, titulos: &[Option<String>], livre: bool) -> Teclas {
        let nada = Teclas { escolhida: None, so_foco: false, sublinhar: false };
        if cfg!(target_os = "macos") {
            return nada;
        }
        let mut e = estado(ctx);
        if !livre {
            guardar(ctx, Estado::default());
            return nada;
        }
        let aberto = Popup::is_any_open(ctx);
        let (alt, so_alt, outra_coisa, janela_ativa, esc) = ctx.input(|i| {
            let outra = i.pointer.any_down()
                || i.events.iter().any(|ev| match ev {
                    Event::Key { key, .. } => !matches!(key, Key::AltLeft | Key::AltRight),
                    Event::PointerMoved(_) | Event::ModifiersChanged(_) | Event::PointerGone => false,
                    _ => true,
                });
            (i.modifiers.alt, i.modifiers.matches_exact(Modifiers::ALT), outra, i.focused, i.key_pressed(Key::Escape))
        });
        if alt && !e.alt {
            // Alt again takes the keyboard from the bar, and does nothing while a menu is open.
            e.usado = aberto || e.barra;
            e.barra = false;
        }
        e.usado |= outra_coisa || !janela_ativa || (alt && !so_alt);
        let solto = e.alt && !alt;
        e.alt = alt;
        let mut foco_na_barra = false;
        if solto && !e.usado {
            e.barra = true;
            foco_na_barra = true;
        }
        if e.barra && (!janela_ativa || ctx.input(|i| i.pointer.any_down())) {
            e.barra = false;
        }
        if e.barra && esc && !aberto {
            e.barra = false;
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            ctx.memory_mut(|m| m.stop_text_input());
        }
        if !aberto && !e.barra {
            e.teclado = false;
        }

        let (mut escolhida, mut so_foco) = Teclas::procurar(ctx, titulos, true, None);
        if escolhida.is_none() && e.barra && !aberto {
            (escolhida, so_foco) = Teclas::procurar(ctx, titulos, false, None);
        }
        if escolhida.is_some() {
            e.usado = true;
            e.barra = false;
            e.teclado = true;
        } else if foco_na_barra {
            escolhida = titulos.iter().position(Option::is_some);
            so_foco = true;
        }
        e.teclado |= e.barra;
        guardar(ctx, e);
        Teclas { escolhida, so_foco, sublinhar: so_alt || e.barra || e.teclado }
    }

    /// The access keys of the entries of a menu, before they are drawn: only the last submenu open takes the letters.
    pub fn do_menu(ui: &Ui, titulos: &[Option<String>]) -> Teclas {
        let e = estado(ui.ctx());
        let sublinhar = e.teclado && !cfg!(target_os = "macos");
        let ultimo = MenuState::from_ui(ui, |s, _| s.open_item.is_none());
        if !ultimo || ui.is_sizing_pass() || cfg!(target_os = "macos") {
            return Teclas { escolhida: None, so_foco: false, sublinhar };
        }
        // The entry with the focus is kept by `escolher`.
        let com_foco = ui.data(|d| d.get_temp::<(Id, usize)>(ui.scope_id().with("pp-tecla")));
        let com_foco = com_foco.filter(|(id, _)| ui.memory(|m| m.has_focus(*id))).map(|(_, n)| n);
        let (escolhida, so_foco) = Teclas::procurar(ui.ctx(), titulos, false, com_foco);
        Teclas { escolhida, so_foco, sublinhar }
    }

    /// Draws the entry `n` with `desenhar`, pressed with the keyboard when it is the chosen one. `desenhar` must draw a
    /// button as the first widget of the `Ui`. Returns what `desenhar` returned and whether the entry was pressed here.
    pub fn escolher<R>(&self, ui: &mut Ui, menu: Id, n: usize, desenhar: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
        if self.escolhida != Some(n) {
            return (desenhar(ui), false);
        }
        let id = ui.next_auto_id();
        ui.memory_mut(|m| m.request_focus(id));
        ui.data_mut(|d| d.insert_temp(menu.with("pp-tecla"), (id, n)));
        if self.so_foco {
            return (desenhar(ui), false);
        }
        let enter = Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let antes = ui.input_mut(|i| std::mem::replace(&mut i.events, vec![enter]));
        let r = desenhar(ui);
        ui.input_mut(|i| i.events = antes);
        ui.ctx().request_repaint();
        (r, true)
    }

    /// The caption without the marker, with its letter underlined while the keyboard is in use.
    pub fn rotulo(&self, ui: &Ui, titulo: &str) -> WidgetText {
        let texto = pp_app_core::main_window_commands::remove_access_key_marker(Some(titulo));
        let Some((_, posicao)) = tecla_de_acesso(titulo).filter(|_| self.sublinhar) else { return texto.into() };
        let mut limites = texto.char_indices().map(|(i, _)| i).chain([texto.len()]).skip(posicao);
        let (inicio, fim) = (limites.next().unwrap_or(0), limites.next().unwrap_or(texto.len()));
        let fonte = ui.style().override_font_id.clone().unwrap_or_else(|| egui::TextStyle::Button.resolve(ui.style()));
        let normal = TextFormat { font_id: fonte, color: egui::Color32::PLACEHOLDER, ..Default::default() };
        let sublinhado = TextFormat { underline: Stroke::new(1.0, ui.visuals().text_color()), ..normal.clone() };
        let mut trabalho = LayoutJob::default();
        trabalho.append(&texto[..inicio], 0.0, normal.clone());
        trabalho.append(&texto[inicio..fim], 0.0, sublinhado);
        trabalho.append(&texto[fim..], 0.0, normal);
        trabalho.into()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_tecla_de_acesso_e_a_sua_posicao() {
        assert_eq!(tecla_de_acesso("_Ficheiro"), Some(('F', 0)));
        assert_eq!(tecla_de_acesso("Pu_nch Cards..."), Some(('n', 2)));
        assert_eq!(tecla_de_acesso("a__b_c"), Some(('c', 3)));
        assert_eq!(tecla_de_acesso("Sem tecla"), None);
        assert_eq!(tecla_de_acesso("fim_"), None);
        assert_eq!(tecla_da_entrada("(100%)"), Some('1'));
        assert_eq!(tecla_da_entrada("Co_lar"), Some('l'));
    }

    /// In Portuguese no two entries of a menu have the same access key.
    #[test]
    fn as_teclas_de_cada_menu_em_portugues_sao_diferentes() {
        use crate::menus::{Entrada, MENU_PRINCIPAL, Titulo};
        fn ver(entradas: &[Entrada]) {
            let mut vistas: Vec<(char, String)> = Vec::new();
            for e in entradas {
                let titulo = match e {
                    Entrada::Item(i) => i.titulo,
                    Entrada::Sub { titulo, filhos, .. } => {
                        ver(filhos);
                        *titulo
                    }
                    Entrada::Separador { .. } => continue,
                };
                let Titulo::Texto(_, chave) = titulo else { continue };
                let texto = pp_core::textos::consultar_em("pt", "UIText", chave).unwrap_or("");
                let Some((tecla, _)) = tecla_de_acesso(texto) else { continue };
                let tecla = tecla.to_lowercase().next().unwrap_or(tecla);
                if let Some((_, outro)) = vistas.iter().find(|(t, o)| *t == tecla && o != texto) {
                    panic!("{texto} and {outro} have the same key");
                }
                vistas.push((tecla, texto.to_string()));
            }
        }
        ver(MENU_PRINCIPAL);
    }
}
