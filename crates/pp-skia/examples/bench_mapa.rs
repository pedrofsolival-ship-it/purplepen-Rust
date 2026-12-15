//! Medição de desempenho (leitura do OCAD e desenho do mapa) para comparação com o C#.
//! Uso: bench_mapa <ficheiro.ocd> <fontes> <iteracoes> <largura_px> <saida.png>
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use pp_graphics::graphics_target::BitmapGraphicsTarget;
use pp_map::map::Map;
use pp_map::ocad::io::read_file_bytes;
use pp_map::render_options::{RenderOptions, RenderTemplateOption};
use pp_skia::text::initialize_fonts;
use pp_skia::{SkiaBitmapGraphicsTarget, SkiaFileLoader, SkiaFontLoader, SkiaTextMetrics};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (ocd, fonts, n, width, png) = (&a[1], &a[2], a[3].parse::<usize>().unwrap(), a[4].parse::<i32>().unwrap(), &a[5]);
    initialize_fonts(&SkiaFontLoader, std::path::Path::new(fonts)).unwrap();
    let bytes = std::fs::read(ocd).unwrap();
    let dir = std::path::Path::new(ocd).parent().unwrap().to_string_lossy().to_string();
    let mk = || Map::with_file_loader(Arc::new(SkiaTextMetrics), Some(Arc::new(SkiaFileLoader::new(Some(&dir)))));
    let mut load = Vec::new();
    let mut map = mk();
    for _ in 0..n {
        let t = Instant::now();
        let mut m = mk();
        read_file_bytes(&bytes, ocd, &mut m).unwrap();
        load.push(t.elapsed().as_secs_f64() * 1000.0);
        map = m;
    }
    println!("simbolos={} simdefs={}", map.all_symbols().len(), map.all_symdefs().len());
    let b = map.bounds();
    println!("limites={:.3},{:.3},{:.3},{:.3}", b.x, b.y, b.width, b.height);
    let height = (width as f32 * b.height / b.width).ceil() as i32;
    let mut draw = Vec::new();
    for i in 0..n {
        let t = Instant::now();
        let mut tg = SkiaBitmapGraphicsTarget::new(width, height, false, Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0)), b, true, None, 1.0).unwrap();
        let opts = RenderOptions {
            min_resolution: b.width / width as f32,
            use_pattern_bitmaps: false,
            render_templates: RenderTemplateOption::MapOnly,
            blend_overprinted_colors: true,
            ..Default::default()
        };
        map.draw(&mut tg, b, &opts, None).unwrap();
        let bmp = tg.finish_bitmap().unwrap();
        draw.push(t.elapsed().as_secs_f64() * 1000.0);
        if i == n - 1 {
            let mut out = Vec::new();
            bmp.write_to_stream(GraphicsBitmapFormat::Png, &mut out, 100).unwrap();
            std::fs::write(png, out).unwrap();
        }
    }
    println!("leitura_ms={}", load.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(","));
    println!("desenho_ms={}", draw.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(","));
    let _ = RectangleF::default();
}
