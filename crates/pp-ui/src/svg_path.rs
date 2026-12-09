//! Reader of SVG path data (the `d` attribute, the syntax of `Geometry.Parse` of Avalonia and of
//! `SKPath.ParseSvgPathData` of SkiaSharp), flattened into polylines. Supports `M L H V C S Q T A Z` in absolute and
//! relative form. The result is in the units of the data (the icons use a 24 x 24 grid).

use std::f64::consts::PI;

/// A point `(x, y)`.
pub type Ponto = (f64, f64);

/// One sub path flattened into line segments.
#[derive(Debug, Clone, PartialEq)]
pub struct Subcaminho {
    /// The vertices, the first one being the start point.
    pub pontos: Vec<Ponto>,
    /// True when the sub path ended with `Z`.
    pub fechado: bool,
    /// The circular arcs (`A` with equal radii) of the sub path, so that a stroke can follow the true curve.
    pub arcos: Vec<ArcoCircular>,
}

/// A circular arc of a sub path: vertices `inicio..=fim` of `pontos` are its flattening.
#[derive(Debug, Clone, PartialEq)]
pub struct ArcoCircular {
    /// Index of the start vertex in `pontos`.
    pub inicio: usize,
    /// Index of the end vertex in `pontos`.
    pub fim: usize,
    /// Center, in the units of the data.
    pub centro: Ponto,
    /// Radius, in the units of the data.
    pub raio: f64,
    /// Start angle (radians, y down).
    pub angulo: f64,
    /// Signed sweep (radians; positive turns clockwise on the screen).
    pub varrimento: f64,
}

/// Error of the reader, with the byte position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErroCaminho {
    /// Byte position in the data.
    pub posicao: usize,
    /// What was expected.
    pub mensagem: &'static str,
}

struct Leitor<'a> {
    b: &'a [u8],
    i: usize,
}

impl Leitor<'_> {
    fn espacos(&mut self) {
        while self.i < self.b.len() && (self.b[self.i].is_ascii_whitespace() || self.b[self.i] == b',') {
            self.i += 1;
        }
    }

    fn erro<T>(&self, mensagem: &'static str) -> Result<T, ErroCaminho> {
        Err(ErroCaminho { posicao: self.i, mensagem })
    }

    /// True when a number (not a command letter) follows.
    fn tem_numero(&mut self) -> bool {
        self.espacos();
        self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'+' | b'-' | b'.')
    }

    fn numero(&mut self) -> Result<f64, ErroCaminho> {
        self.espacos();
        let inicio = self.i;
        if self.i < self.b.len() && matches!(self.b[self.i], b'+' | b'-') {
            self.i += 1;
        }
        let mut digitos = 0;
        while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
            self.i += 1;
            digitos += 1;
        }
        if self.i < self.b.len() && self.b[self.i] == b'.' {
            self.i += 1;
            while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
                self.i += 1;
                digitos += 1;
            }
        }
        if digitos == 0 {
            self.i = inicio;
            return self.erro("number expected");
        }
        if self.i < self.b.len() && matches!(self.b[self.i], b'e' | b'E') {
            let mut j = self.i + 1;
            if j < self.b.len() && matches!(self.b[j], b'+' | b'-') {
                j += 1;
            }
            if j < self.b.len() && self.b[j].is_ascii_digit() {
                while j < self.b.len() && self.b[j].is_ascii_digit() {
                    j += 1;
                }
                self.i = j;
            }
        }
        match std::str::from_utf8(&self.b[inicio..self.i]).ok().and_then(|t| t.parse::<f64>().ok()) {
            Some(v) => Ok(v),
            None => self.erro("invalid number"),
        }
    }

    /// An arc flag: one character, `0` or `1`, which may be glued to the next number.
    fn bandeira(&mut self) -> Result<bool, ErroCaminho> {
        self.espacos();
        match self.b.get(self.i) {
            Some(b'0') => {
                self.i += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.i += 1;
                Ok(true)
            }
            _ => self.erro("arc flag expected"),
        }
    }

    fn par(&mut self) -> Result<Ponto, ErroCaminho> {
        Ok((self.numero()?, self.numero()?))
    }
}

/// Starts the sub path at `de` when the previous one was closed.
fn abrir(atual: &mut Option<Subcaminho>, de: Ponto) {
    if atual.is_none() {
        *atual = Some(Subcaminho { pontos: vec![de], fechado: false, arcos: Vec::new() });
    }
}

/// Number of line segments Skia uses for a curve edge, from the deviation `(dx, dy)` of the curve in the 26.6 fixed point of the
/// supersampled device space (`diff_to_shift` of `SkEdge.cpp`, with 4x supersampling).
pub(crate) fn passos_skia(dx: f64, dy: f64) -> u32 {
    let (dx, dy) = (dx.abs(), dy.abs());
    let cheap = if dx > dy { dx + dy / 2.0 } else { dy + dx / 2.0 };
    let dist = ((cheap + 16.0) as u64) >> 5;
    (64 - dist.leading_zeros()) / 2
}

fn cubica(p0: Ponto, p1: Ponto, p2: Ponto, p3: Ponto, esc: Option<f64>, saida: &mut Vec<Ponto>) {
    let comprimento = dist(p0, p1) + dist(p1, p2) + dist(p2, p3);
    let mut n = ((comprimento * 2.0).ceil() as usize).clamp(8, 96);
    if let Some(e) = esc {
        // `cubic_delta_from_line` of Skia, on both axes, in 26.6 supersampled units (x 256 per pixel).
        let delta = |a: f64, b: f64, c: f64, d: f64| {
            let um = (a * 8.0 - b * 15.0 + 6.0 * c + d) * 19.0 / 512.0;
            let dois = (a + 6.0 * b - c * 15.0 + d * 8.0) * 19.0 / 512.0;
            um.abs().max(dois.abs())
        };
        let f = e * 256.0;
        let dx = delta(p0.0 * f, p1.0 * f, p2.0 * f, p3.0 * f);
        let dy = delta(p0.1 * f, p1.1 * f, p2.1 * f, p3.1 * f);
        n = 1usize << (passos_skia(dx, dy) + 1).min(6);
    }
    for k in 1..=n {
        let t = k as f64 / n as f64;
        let u = 1.0 - t;
        let a = u * u * u;
        let b = 3.0 * u * u * t;
        let c = 3.0 * u * t * t;
        let d = t * t * t;
        saida.push((a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1));
    }
}

fn dist(a: Ponto, b: Ponto) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// An elliptical arc from the current point (SVG endpoint form), appended as vertices. Returns the center, radius, start
/// angle and sweep when the arc is circular.
#[allow(clippy::too_many_arguments)]
fn arco(
    de: Ponto,
    mut rx: f64,
    mut ry: f64,
    rot_graus: f64,
    grande: bool,
    varrimento: bool,
    para: Ponto,
    esc: Option<f64>,
    saida: &mut Vec<Ponto>,
) -> Option<(Ponto, f64, f64, f64)> {
    if de == para {
        return None;
    }
    rx = rx.abs();
    ry = ry.abs();
    if rx == 0.0 || ry == 0.0 {
        saida.push(para);
        return None;
    }
    let phi = rot_graus.to_radians();
    let (sp, cp) = phi.sin_cos();
    let dx = (de.0 - para.0) / 2.0;
    let dy = (de.1 - para.1) / 2.0;
    let x1 = cp * dx + sp * dy;
    let y1 = -sp * dx + cp * dy;
    let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut coef = if den == 0.0 { 0.0 } else { (num / den).max(0.0).sqrt() };
    if grande == varrimento {
        coef = -coef;
    }
    let cx1 = coef * rx * y1 / ry;
    let cy1 = -coef * ry * x1 / rx;
    let cx = cp * cx1 - sp * cy1 + (de.0 + para.0) / 2.0;
    let cy = sp * cx1 + cp * cy1 + (de.1 + para.1) / 2.0;
    let ang = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let t1 = ang(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dt = ang((x1 - cx1) / rx, (y1 - cy1) / ry, (-x1 - cx1) / rx, (-y1 - cy1) / ry);
    if !varrimento && dt > 0.0 {
        dt -= 2.0 * PI;
    } else if varrimento && dt < 0.0 {
        dt += 2.0 * PI;
    }
    let mut n = ((dt.abs() / (PI / 48.0)).ceil() as usize).max(4);
    if let Some(e) = esc {
        // Skia splits the arc into conics of at most 90 degrees, each into 2^pow2 quads (tolerance 0.25 px), and each quad
        // into 2^shift lines.
        let r = rx.min(ry) * e;
        let pedacos = (dt.abs() / (PI / 2.0) - 1e-9).ceil().max(1.0);
        let teta = dt.abs() / pedacos;
        let w = (teta / 2.0).cos();
        let k = ((w - 1.0) / (4.0 * (2.0 + (w - 1.0)))).abs();
        let mut erro = k * 2.0 * r * (1.0 / w - w) / 1.0;
        let mut pot2 = 0u32;
        while erro > 0.25 {
            erro /= 4.0;
            pot2 += 1;
        }
        let fi = teta / f64::from(1u32 << pot2);
        let m = r * (1.0 / (fi / 2.0).cos() - (fi / 2.0).cos());
        let passos = passos_skia(128.0 * m, 0.0).max(1);
        n = (pedacos as usize) * (1usize << pot2) * (1usize << passos);
    }
    for k in 1..n {
        let t = t1 + dt * k as f64 / n as f64;
        let (st, ct) = t.sin_cos();
        saida.push((cp * rx * ct - sp * ry * st + cx, sp * rx * ct + cp * ry * st + cy));
    }
    saida.push(para);
    (rx == ry).then_some(((cx, cy), rx, t1 + phi, dt))
}

/// Reads path data into flattened sub paths.
pub fn ler(dados: &str) -> Result<Vec<Subcaminho>, ErroCaminho> {
    ler_com(dados, None)
}

/// Like `ler`, but flattens the curves with the number of segments that Skia uses for a drawing of `escala` pixels per
/// unit of the data (the bitmaps of the C# application come from Skia, whose coarse edges the icons reproduce).
pub fn ler_para_pixels(dados: &str, escala: f64) -> Result<Vec<Subcaminho>, ErroCaminho> {
    ler_com(dados, Some(escala))
}

fn ler_com(dados: &str, esc: Option<f64>) -> Result<Vec<Subcaminho>, ErroCaminho> {
    let mut l = Leitor { b: dados.as_bytes(), i: 0 };
    let mut saida: Vec<Subcaminho> = Vec::new();
    let mut atual: Option<Subcaminho> = None;
    let mut cur: Ponto = (0.0, 0.0);
    let mut inicio: Ponto = (0.0, 0.0);
    // Last control point for S and T, and the kind of the previous command.
    let mut ctrl: Ponto = (0.0, 0.0);
    let mut anterior = b' ';
    let mut cmd = b' ';
    loop {
        l.espacos();
        if l.i >= l.b.len() {
            break;
        }
        let c = l.b[l.i];
        if c.is_ascii_alphabetic() {
            cmd = c;
            l.i += 1;
            if matches!(cmd, b'Z' | b'z') {
                if let Some(mut s) = atual.take() {
                    s.fechado = true;
                    saida.push(s);
                }
                cur = inicio;
                anterior = b'Z';
                // A drawing command after Z starts a new sub path at the start point.
                continue;
            }
        } else if !l.tem_numero() || cmd == b' ' {
            return l.erro("command expected");
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { cur } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (x, y) = l.par()?;
                if let Some(s) = atual.take() {
                    saida.push(s);
                }
                cur = (ox + x, oy + y);
                inicio = cur;
                atual = Some(Subcaminho { pontos: vec![cur], fechado: false, arcos: Vec::new() });
                // The pairs that follow are implicit line-to commands.
                cmd = if rel { b'l' } else { b'L' };
                anterior = b'M';
                continue;
            }
            b'L' => {
                let (x, y) = l.par()?;
                abrir(&mut atual, cur);
                cur = (ox + x, oy + y);
                if let Some(s) = atual.as_mut() {
                    s.pontos.push(cur);
                }
            }
            b'H' => {
                let x = l.numero()?;
                abrir(&mut atual, cur);
                cur = (ox + x, cur.1);
                if let Some(s) = atual.as_mut() {
                    s.pontos.push(cur);
                }
            }
            b'V' => {
                let y = l.numero()?;
                abrir(&mut atual, cur);
                cur = (cur.0, oy + y);
                if let Some(s) = atual.as_mut() {
                    s.pontos.push(cur);
                }
            }
            b'C' | b'S' => {
                let (p1, p2, p3);
                if cmd.eq_ignore_ascii_case(&b'C') {
                    let a = l.par()?;
                    let b = l.par()?;
                    let c3 = l.par()?;
                    p1 = (ox + a.0, oy + a.1);
                    p2 = (ox + b.0, oy + b.1);
                    p3 = (ox + c3.0, oy + c3.1);
                } else {
                    let b = l.par()?;
                    let c3 = l.par()?;
                    p1 = if matches!(anterior, b'C' | b'S') {
                        (2.0 * cur.0 - ctrl.0, 2.0 * cur.1 - ctrl.1)
                    } else {
                        cur
                    };
                    p2 = (ox + b.0, oy + b.1);
                    p3 = (ox + c3.0, oy + c3.1);
                }
                abrir(&mut atual, cur);
                if let Some(s) = atual.as_mut() {
                    cubica(cur, p1, p2, p3, esc, &mut s.pontos);
                }
                ctrl = p2;
                cur = p3;
                anterior = b'C';
                continue;
            }
            b'Q' | b'T' => {
                let (q1, q2);
                if cmd.eq_ignore_ascii_case(&b'Q') {
                    let a = l.par()?;
                    let b = l.par()?;
                    q1 = (ox + a.0, oy + a.1);
                    q2 = (ox + b.0, oy + b.1);
                } else {
                    let b = l.par()?;
                    q1 = if matches!(anterior, b'Q' | b'T') {
                        (2.0 * cur.0 - ctrl.0, 2.0 * cur.1 - ctrl.1)
                    } else {
                        cur
                    };
                    q2 = (ox + b.0, oy + b.1);
                }
                abrir(&mut atual, cur);
                // Elevate the quadratic curve to a cubic one.
                let p1 = (cur.0 + 2.0 / 3.0 * (q1.0 - cur.0), cur.1 + 2.0 / 3.0 * (q1.1 - cur.1));
                let p2 = (q2.0 + 2.0 / 3.0 * (q1.0 - q2.0), q2.1 + 2.0 / 3.0 * (q1.1 - q2.1));
                if let Some(s) = atual.as_mut() {
                    cubica(cur, p1, p2, q2, esc, &mut s.pontos);
                }
                ctrl = q1;
                cur = q2;
                anterior = b'Q';
                continue;
            }
            b'A' => {
                let rx = l.numero()?;
                let ry = l.numero()?;
                let rot = l.numero()?;
                let grande = l.bandeira()?;
                let varr = l.bandeira()?;
                let (x, y) = l.par()?;
                abrir(&mut atual, cur);
                let destino = (ox + x, oy + y);
                if let Some(s) = atual.as_mut() {
                    let inicio = s.pontos.len() - 1;
                    if let Some((centro, raio, angulo, varrimento)) =
                        arco(cur, rx, ry, rot, grande, varr, destino, esc, &mut s.pontos)
                    {
                        s.arcos.push(ArcoCircular {
                            inicio,
                            fim: s.pontos.len() - 1,
                            centro,
                            raio,
                            angulo,
                            varrimento,
                        });
                    }
                }
                cur = destino;
            }
            _ => return l.erro("unknown command"),
        }
        anterior = cmd.to_ascii_uppercase();
    }
    if let Some(s) = atual.take() {
        saida.push(s);
    }
    Ok(saida)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn linhas_absolutas_e_relativas() {
        let s = ler("M1,2 L3,2 h2 v3 l-1,-1 Z").unwrap_or_default();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].pontos, vec![(1.0, 2.0), (3.0, 2.0), (5.0, 2.0), (5.0, 5.0), (4.0, 4.0)]);
        assert!(s[0].fechado);
    }

    #[test]
    fn par_implicito_depois_de_m_e_varios_subcaminhos() {
        let s = ler("M0 0 4 0 4 4 M10,10 L11,11").unwrap_or_default();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].pontos, vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)]);
        assert!(!s[0].fechado);
        assert_eq!(s[1].pontos[0], (10.0, 10.0));
    }

    #[test]
    fn arco_de_meia_circunferencia_passa_pelo_topo() {
        // Half circle of radius 5 from (0,0) to (10,0), sweep flag 1: it goes through (5,-5) in y-down space.
        let s = ler("M0,0 A5,5 0 0 1 10,0").unwrap_or_default();
        let topo = s[0].pontos.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        assert!((topo + 5.0).abs() < 0.02, "topo {topo}");
        assert_eq!(*s[0].pontos.last().unwrap_or(&(0.0, 0.0)), (10.0, 0.0));
    }

    #[test]
    fn bandeiras_coladas_e_cubicas() {
        let s = ler("M12,2A10,10 0 0,1 22,12 C22,17.52 17.52,22 12,22 S2,17.52 2,12 Z").unwrap_or_default();
        assert_eq!(s.len(), 1);
        let ultimo = s[0].pontos.last().copied().unwrap_or((0.0, 0.0));
        assert!((ultimo.0 - 2.0).abs() < 1e-9 && (ultimo.1 - 12.0).abs() < 1e-9);
        let colado = ler("M0,0a1,1 0 11 2,0").unwrap_or_default();
        assert_eq!(colado.len(), 1);
    }

    #[test]
    fn erros_com_posicao() {
        assert!(ler("M1,2 L3").is_err());
        assert!(ler("1,2").is_err());
        assert!(ler("M1,2 X3,4").is_err());
        assert_eq!(ler("").map(|v| v.len()), Ok(0));
    }

    #[test]
    fn os_nove_contornos_dos_icones_sao_lidos() {
        for (nome, dados) in crate::icones::CONTORNOS {
            for d in *dados {
                assert!(ler(d).is_ok(), "{nome}: {d}");
            }
        }
    }
}
