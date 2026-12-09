//! Small anti-aliased rasterizer for the icons: fills polygons (non-zero or even-odd rule) and strokes polylines with
//! round caps and joins, like the SkiaSharp calls of `VectorIconConverter.cs`. Coverage is accumulated on `SUBLINHAS` sample lines per
//! pixel with crossings rounded to quarter pixels, which reproduces the Skia bitmaps of the C# application.

use crate::svg_path::{Ponto, Subcaminho};

/// Sample lines per pixel row: 4, like the supersampling anti-aliasing of Skia (`SkScan_AntiPath`, `SHIFT = 2`), which draws
/// the bitmaps of the C# application. The crossings are rounded to a quarter of a pixel, as Skia does.
const SUBLINHAS: usize = 4;

/// Fill rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regra {
    /// Non-zero winding (the stroke union).
    NaoZero,
    /// Even-odd (the default of `Geometry.Parse` in Avalonia).
    ParImpar,
}

/// A polygon with all vertices in pixel units.
pub type Poligono = Vec<Ponto>;

/// Polygons that cover the stroke of the sub paths: one quad per segment plus one disc per vertex (round joins and
/// caps), and one band per circular arc (`faixa_do_arco`). All have the same orientation, so the non-zero rule gives
/// their union.
pub fn contorno_do_traco(caminhos: &[Subcaminho], largura: f64, escala: f64) -> Vec<Poligono> {
    let r = largura * escala / 2.0;
    let mut saida = Vec::new();
    for c in caminhos {
        let pts: Vec<Ponto> = c.pontos.iter().map(|p| (p.0 * escala, p.1 * escala)).collect();
        let n = pts.len();
        if n == 0 {
            continue;
        }
        // Segments and inner vertices of the circular arcs are replaced by the band of the arc.
        let mut seg_no_arco = vec![false; n];
        let mut vert_no_arco = vec![false; n];
        for a in &c.arcos {
            let Some(faixa) = faixa_do_arco(a, r, escala) else { continue };
            saida.push(faixa);
            for k in a.inicio..a.fim {
                seg_no_arco[k] = true;
                if k > a.inicio {
                    vert_no_arco[k] = true;
                }
            }
        }
        for (k, p) in pts.iter().enumerate() {
            if !vert_no_arco[k] {
                saida.push(disco(*p, r));
            }
        }
        let total = if c.fechado { n } else { n.saturating_sub(1) };
        for k in (0..total).filter(|k| !seg_no_arco[*k]) {
            let a = pts[k];
            let b = pts[(k + 1) % n];
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-9 {
                continue;
            }
            let (nx, ny) = (-dy / len * r, dx / len * r);
            // Counter-clockwise in screen space (y down): the same orientation as `disco`.
            saida.push(vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]);
        }
    }
    saida
}

/// The stroke of a circular arc as Skia draws it (`SkPath::arcTo` in SVG form, then `SkStroke`, then `SkEdgeBuilder`):
/// the arc becomes conics of at most 120 degrees; the stroker offsets each conic, on the outer and on the inner side, by
/// quadratic Beziers whose control point is the meeting point of the end tangents, splitting a conic in half (in its
/// parameter) while the middle of the quad is 0.25 device pixels or more away from the true offset curve; the edge
/// builder then cuts each quad into `2^shift` lines (`diff_to_shift`). The quads bulge outwards between their ends
/// (6 % of the radius at mid quadrant), which a polygon on the centre line misses. `None` when the inner side vanishes.
fn faixa_do_arco(a: &crate::svg_path::ArcoCircular, h: f64, escala: f64) -> Option<Poligono> {
    let raio = a.raio * escala;
    if raio - h <= 1e-6 || a.varrimento.abs() < 1e-9 {
        return None;
    }
    let c = (a.centro.0 * escala, a.centro.1 * escala);
    let dir = |ang: f64| (ang.cos(), ang.sin());
    let pecas = (a.varrimento.abs() / (std::f64::consts::TAU / 3.0)).ceil().max(1.0) as usize;
    let teta = a.varrimento / pecas as f64;
    let mut exterior = vec![];
    let mut interior = vec![];
    for (lado, saida) in [(raio + h, &mut exterior), (raio - h, &mut interior)] {
        let p0 = dir(a.angulo);
        saida.push((c.0 + lado * p0.0, c.1 + lado * p0.1));
        for k in 0..pecas {
            let ini = a.angulo + teta * k as f64;
            // The conic of the piece on the unit circle: ends, control on the bisector, weight cos(teta / 2).
            let w = (teta / 2.0).cos();
            let (q0, q2) = (dir(ini), dir(ini + teta));
            let m = dir(ini + teta / 2.0);
            let q1 = (m.0 / w, m.1 / w);
            let conica = |t: f64| {
                let (u, d) = (1.0 - t, 2.0 * w * t * (1.0 - t));
                let den = u * u + d + t * t;
                ((u * u * q0.0 + d * q1.0 + t * t * q2.0) / den, (u * u * q0.1 + d * q1.1 + t * t * q2.1) / den)
            };
            lado_da_conica(&conica, c, lado, 0.0, 1.0, 0, saida);
        }
    }
    interior.reverse();
    exterior.extend(interior);
    // Same orientation as `disco` (negative shoelace sum, y down).
    let area: f64 = (0..exterior.len())
        .map(|k| {
            let (p, q) = (exterior[k], exterior[(k + 1) % exterior.len()]);
            p.0 * q.1 - q.0 * p.1
        })
        .sum();
    if area > 0.0 {
        exterior.reverse();
    }
    Some(exterior)
}

/// Offsets the part `[t0, t1]` of a conic on the unit circle to the radius `lado` around `c` (`SkPathStroker::conicStroke`)
/// and appends the lines of the quads (without the start point).
fn lado_da_conica(
    conica: &dyn Fn(f64) -> Ponto,
    c: Ponto,
    lado: f64,
    t0: f64,
    t1: f64,
    profundidade: u32,
    saida: &mut Vec<Ponto>,
) {
    let unit = |p: Ponto| {
        let l = (p.0 * p.0 + p.1 * p.1).sqrt();
        (p.0 / l, p.1 / l)
    };
    let (u0, u2) = (unit(conica(t0)), unit(conica(t1)));
    let tm = (t0 + t1) / 2.0;
    let um = unit(conica(tm));
    let pt = |u: Ponto, s: f64| (c.0 + u.0 * s, c.1 + u.1 * s);
    let (a, b) = (pt(u0, lado), pt(u2, lado));
    // The tangents at the ends meet on the bisector, at lado / cos(half angle) from the centre.
    let meio = unit((u0.0 + u2.0, u0.1 + u2.1));
    let cos_meio = meio.0 * u0.0 + meio.1 * u0.1;
    let ctrl = pt(meio, lado / cos_meio);
    let q = |t: f64| {
        let u = 1.0 - t;
        (u * u * a.0 + 2.0 * u * t * ctrl.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * ctrl.1 + t * t * b.1)
    };
    let alvo = pt(um, lado);
    let meio_q = q(0.5);
    let erro = ((meio_q.0 - alvo.0).powi(2) + (meio_q.1 - alvo.1).powi(2)).sqrt();
    if erro >= 0.25 && profundidade < 8 {
        lado_da_conica(conica, c, lado, t0, tm, profundidade + 1, saida);
        lado_da_conica(conica, c, lado, tm, t1, profundidade + 1, saida);
        return;
    }
    // `SkQuadraticEdge`: deviation of the control point in 26.6 fixed point of the 4x supersampled space.
    let fx = |v: f64| (v * 256.0) as i64;
    let dx = (2 * fx(ctrl.0) - fx(a.0) - fx(b.0)) >> 2;
    let dy = (2 * fx(ctrl.1) - fx(a.1) - fx(b.1)) >> 2;
    let shift = crate::svg_path::passos_skia(dx as f64, dy as f64).clamp(1, 6);
    let n = 1usize << shift;
    for k in 1..=n {
        saida.push(q(k as f64 / n as f64));
    }
}

fn disco(c: Ponto, r: f64) -> Poligono {
    let n = ((r * 8.0).ceil() as usize).clamp(16, 64);
    (0..n)
        .map(|k| {
            let t = -(k as f64) / n as f64 * std::f64::consts::TAU;
            (c.0 + r * t.cos(), c.1 + r * t.sin())
        })
        .collect()
}

/// Polygons of the sub paths scaled to pixels (for filling; every sub path counts as closed).
pub fn contorno_do_preenchimento(caminhos: &[Subcaminho], escala: f64) -> Vec<Poligono> {
    caminhos.iter().map(|c| c.pontos.iter().map(|p| (p.0 * escala, p.1 * escala)).collect()).collect()
}

/// Coverage (0 to 1) of `largura x altura` pixels.
pub fn cobertura(poligonos: &[Poligono], largura: usize, altura: usize, regra: Regra) -> Vec<f32> {
    let mut cob = vec![0.0f32; largura * altura];
    // Edges (x0, y0, x1, y1, direction), oriented upwards.
    let mut arestas: Vec<(f64, f64, f64, f64, i32)> = Vec::new();
    for p in poligonos {
        let n = p.len();
        for k in 0..n {
            let a = p[k];
            let b = p[(k + 1) % n];
            if a.1 == b.1 {
                continue;
            }
            if a.1 < b.1 {
                arestas.push((a.0, a.1, b.0, b.1, 1));
            } else {
                arestas.push((b.0, b.1, a.0, a.1, -1));
            }
        }
    }
    let peso = 1.0 / SUBLINHAS as f32;
    let mut cruzamentos: Vec<(f64, i32)> = Vec::new();
    for ly in 0..altura * SUBLINHAS {
        let y = (ly as f64 + 0.5) / SUBLINHAS as f64;
        cruzamentos.clear();
        for &(x0, y0, x1, y1, dir) in &arestas {
            if y >= y0 && y < y1 {
                let x = x0 + (y - y0) / (y1 - y0) * (x1 - x0);
                cruzamentos.push(((x * 4.0).round() / 4.0, dir));
            }
        }
        cruzamentos.sort_by(|a, b| a.0.total_cmp(&b.0));
        let linha = ly / SUBLINHAS;
        let mut enrolamento = 0;
        for k in 0..cruzamentos.len() {
            let antes = enrolamento;
            enrolamento += cruzamentos[k].1;
            let dentro = match regra {
                Regra::NaoZero => antes != 0,
                Regra::ParImpar => antes % 2 != 0,
            };
            if dentro && k > 0 {
                acumular(
                    &mut cob[linha * largura..(linha + 1) * largura],
                    cruzamentos[k - 1].0,
                    cruzamentos[k].0,
                    peso,
                );
            }
        }
    }
    for v in &mut cob {
        *v = v.min(1.0);
    }
    cob
}

/// Adds `peso` times the horizontal coverage of the span `[x0, x1)` to the pixels of a row.
fn acumular(linha: &mut [f32], x0: f64, x1: f64, peso: f32) {
    let x0 = x0.max(0.0);
    let x1 = x1.min(linha.len() as f64);
    if x1 <= x0 {
        return;
    }
    let p0 = x0.floor() as usize;
    let p1 = (x1.ceil() as usize).min(linha.len());
    for (px, v) in linha.iter_mut().enumerate().take(p1).skip(p0) {
        let a = (px as f64).max(x0);
        let b = ((px + 1) as f64).min(x1);
        if b > a {
            *v += (b - a) as f32 * peso;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn quadrado_inteiro_cobre_tudo_e_meio_pixel_cobre_metade() {
        let q = vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        let c = cobertura(&[q], 4, 4, Regra::NaoZero);
        assert!(c.iter().all(|v| (*v - 1.0).abs() < 1e-5));
        let m = vec![(0.5, 0.0), (4.0, 0.0), (4.0, 4.0), (0.5, 4.0)];
        let c = cobertura(&[m], 4, 4, Regra::NaoZero);
        assert!((c[0] - 0.5).abs() < 1e-5 && (c[1] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn par_impar_faz_buraco_e_nao_zero_nao() {
        let grande = vec![(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)];
        let pequeno = vec![(2.0, 2.0), (4.0, 2.0), (4.0, 4.0), (2.0, 4.0)];
        let par = cobertura(&[grande.clone(), pequeno.clone()], 6, 6, Regra::ParImpar);
        assert!(par[3 * 6 + 3] < 1e-5 && par[0] > 0.99);
        let nz = cobertura(&[grande, pequeno], 6, 6, Regra::NaoZero);
        assert!(nz[3 * 6 + 3] > 0.99);
    }

    #[test]
    fn traco_horizontal_tem_a_largura_pedida() {
        let c = vec![Subcaminho { pontos: vec![(2.0, 4.0), (10.0, 4.0)], fechado: false, arcos: vec![] }];
        let p = contorno_do_traco(&c, 2.0, 1.0);
        let cob = cobertura(&p, 12, 8, Regra::NaoZero);
        let coluna: f32 = (0..8).map(|y| cob[y * 12 + 6]).sum();
        assert!((coluna - 2.0).abs() < 0.05, "{coluna}");
    }
}
