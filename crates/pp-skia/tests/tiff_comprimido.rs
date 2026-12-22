//! TIFF files that Skia and the small reader of `bitmap_io` do not read: compressed, with a palette, in separate planes
//! or tiles, CMYK, 1 and 16 bits per sample. The files of `tests/tiff` were made from `ref.png` with ImageMagick 6.9
//! and Pillow; each must give the pixels of the PNG it was made from.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use pp_skia::bitmap::decode_bitmap;
use pp_skia::bitmap_io::read_bitmap_from_stream;
use skia_safe as sk;
use std::path::Path;

fn ler(nome: &str) -> Vec<u8> {
    let caminho = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tiff").join(nome);
    std::fs::read(&caminho).unwrap_or_else(|e| panic!("{}: {e}", caminho.display()))
}

fn pixeis(imagem: &sk::Image) -> Vec<u8> {
    let info = sk::ImageInfo::new(imagem.dimensions(), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    let mut rgba = vec![0; info.compute_min_byte_size()];
    assert!(imagem.read_pixels(&info, &mut rgba, info.min_row_bytes(), (0, 0), sk::image::CachingHint::Allow));
    rgba
}

/// The file has the pixels of the reference, at most `tolerancia` levels away.
fn comparar(ficheiro: &str, referencia: &str, tolerancia: u8) {
    let lido = read_bitmap_from_stream(&ler(ficheiro)).unwrap_or_else(|e| panic!("{ficheiro}: {e}")).bitmap;
    let esperado = read_bitmap_from_stream(&ler(referencia)).unwrap().bitmap;
    assert_eq!(lido.dimensions(), esperado.dimensions(), "{ficheiro}");
    let pior = pixeis(&lido).iter().zip(pixeis(&esperado)).map(|(a, b)| a.abs_diff(b)).max().unwrap();
    assert!(pior <= tolerancia, "{ficheiro}: {pior} levels away");
}

#[test]
fn os_tiff_comprimidos_tem_os_pixeis_do_original() {
    for nome in ["rgb-LZW", "rgb-Zip", "rgb-RLE", "rgb-planos", "rgb-ladrilhos", "rgb16-LZW"] {
        comparar(&format!("{nome}.tif"), "ref.png", 0);
    }
    // JPEG loses a little at the edges.
    comparar("rgb-JPEG.tif", "ref.png", 12);
}

#[test]
fn os_tiff_com_paleta_tem_as_cores_da_paleta() {
    for nome in ["paleta2-None", "paleta2-LZW", "paleta2-Zip-MSB", "paleta8-None", "paleta8-LZW"] {
        comparar(&format!("{nome}.tif"), "ref.png", 0);
    }
    comparar("paleta4-LZW.tif", "ref-paleta4.png", 0);
}

#[test]
fn os_tiff_de_um_bit_e_cmyk() {
    comparar("bilevel-G4.tif", "ref-bilevel.png", 0);
    comparar("cmyk-LZW.tif", "ref.png", 2);
}

/// The resolution comes from the tags, and the loader of the maps and backgrounds reads the same files.
#[test]
fn a_resolucao_e_o_carregador_dos_mapas() {
    let dados = ler("rgb-LZW.tif");
    assert_eq!(read_bitmap_from_stream(&dados).unwrap().horizontal_resolution, 300.0);
    assert!(decode_bitmap(&dados).is_some());
}

/// A damaged file is an error, never a panic.
#[test]
fn um_tiff_estragado_e_um_erro() {
    for nome in ["rgb-LZW.tif", "paleta8-LZW.tif", "paleta2-Zip-MSB.tif", "bilevel-G4.tif"] {
        let dados = ler(nome);
        for corte in [9, dados.len() / 3, dados.len() / 2, dados.len() - 5] {
            let _ = read_bitmap_from_stream(&dados[..corte]);
        }
        for i in (0..dados.len()).step_by(3) {
            let mut mudado = dados.clone();
            mudado[i] ^= 0xFF;
            let _ = read_bitmap_from_stream(&mudado);
        }
    }
}
