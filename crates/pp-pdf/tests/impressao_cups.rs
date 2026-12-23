//! The printing of Linux and macOS through CUPS (`pp_pdf::system_printing`, `lpstat` and `lp`), end to end. Only with
//! the variable `PP_IMPRESSORA_CUPS` set to the name of a CUPS printer that is safe to print on (a virtual PDF printer,
//! such as the one of `printer-driver-cups-pdf`); without it the tests only check what needs no printer.

#![cfg(not(windows))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use pp_core::printing_abstractions::PrintingError;
use pp_core::progress::NoProgress;
use pp_graphics::geometry::SizeF;
use pp_pdf::system_printing::{PrintJob, installed_printers, print_pdf_file};
use std::path::{Path, PathBuf};

fn pasta(nome: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("impressao-cups").join(nome);
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// A PDF file of one A4 page.
fn pdf(pasta: &Path) -> PathBuf {
    let ficheiro = pasta.join("uma pagina.pdf");
    let mut writer = pp_pdf::PdfDocumentWriter::new(&ficheiro.to_string_lossy(), "uma pagina", false);
    let target = writer.begin_page(SizeF::new(8.27, 11.69)).unwrap();
    writer.end_page(target).unwrap();
    writer.save().unwrap();
    ficheiro
}

fn impressora() -> Option<String> {
    std::env::var("PP_IMPRESSORA_CUPS").ok().filter(|p| !p.is_empty())
}

#[test]
fn imprimir_para_ficheiro_copia_o_pdf() {
    let p = pasta("ficheiro");
    let origem = pdf(&p);
    let saida = p.join("saida.pdf");
    let job =
        PrintJob { printer: "qualquer", pdf_path: &origem, title: "ensaio", output_file: Some(&saida), settings: None };
    print_pdf_file(&job, &mut NoProgress).unwrap();
    assert_eq!(std::fs::read(&saida).unwrap(), std::fs::read(&origem).unwrap());
}

#[test]
fn a_impressora_de_ensaio_esta_na_lista_e_recebe_o_trabalho() {
    let Some(nome) = impressora() else {
        eprintln!("saltado: sem PP_IMPRESSORA_CUPS");
        return;
    };
    let lista = installed_printers().expect("lpstat");
    assert!(lista.names.contains(&nome), "{nome} em {:?}", lista.names);
    let p = pasta("cups");
    let origem = pdf(&p);
    let job =
        PrintJob { printer: &nome, pdf_path: &origem, title: "Purple Pen ensaio", output_file: None, settings: None };
    print_pdf_file(&job, &mut NoProgress).expect("lp aceitou o trabalho");
}

#[test]
fn uma_impressora_que_nao_existe_e_um_erro() {
    if impressora().is_none() {
        eprintln!("saltado: sem PP_IMPRESSORA_CUPS");
        return;
    }
    let p = pasta("inexistente");
    let origem = pdf(&p);
    let job =
        PrintJob { printer: "nao-existe-pp", pdf_path: &origem, title: "ensaio", output_file: None, settings: None };
    match print_pdf_file(&job, &mut NoProgress) {
        Err(PrintingError::Failed(texto)) => assert!(!texto.is_empty()),
        outro => panic!("esperado um erro do lp: {outro:?}"),
    }
}

/// A PDF file of pages of the given sizes (points), written by hand; each page has a black square of 50 points at
/// (10, 10) from its lower left corner.
fn pdf_com_quadrados(pasta: &Path, tamanhos: &[(u32, u32)]) -> PathBuf {
    let n = tamanhos.len();
    let conteudo = "0 0 0 rg 10 10 50 50 re f";
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + 2 * i)).collect();
    let mut objetos = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")),
    ];
    for (i, (w, h)) in tamanhos.iter().enumerate() {
        objetos.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {} 0 R >>", 4 + 2 * i));
        objetos.push(format!("<< /Length {} >>\nstream\n{conteudo}\nendstream", conteudo.len()));
    }
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objetos.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).as_bytes());
    for o in offsets {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objetos.len() + 1).as_bytes(),
    );
    let ficheiro = pasta.join("quadrados.pdf");
    std::fs::write(&ficheiro, pdf).unwrap();
    ficheiro
}

/// The side of the black square of the first page of a PDF file, in points (rendered at 72 dpi).
fn lado_do_quadrado(ficheiro: &Path) -> u32 {
    let pagina = pp_pdf::rasterize_page_of_file(ficheiro, 0, 72.0).unwrap();
    (0..pagina.height)
        .map(|y| (0..pagina.width).filter(|&x| pagina.pixel(x, y).unwrap()[0] < 128).count() as u32)
        .max()
        .unwrap_or(0)
}

/// Each page is printed on its own paper and at its own scale: a Letter page on a printer of A4 paper is not shrunk.
/// Only with `PP_IMPRESSORA_CUPS` and `PP_PASTA_CUPS_PDF`, the folder where that virtual printer writes its files.
#[test]
fn cada_pagina_sai_no_seu_papel_e_na_sua_escala() {
    let (Some(nome), Some(saidas)) = (impressora(), std::env::var_os("PP_PASTA_CUPS_PDF").map(PathBuf::from)) else {
        eprintln!("saltado: sem PP_IMPRESSORA_CUPS e PP_PASTA_CUPS_PDF");
        return;
    };
    let antes: Vec<_> = std::fs::read_dir(&saidas).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    let p = pasta("papel");
    let origem = pdf_com_quadrados(&p, &[(612, 792), (842, 595)]);
    let job =
        PrintJob { printer: &nome, pdf_path: &origem, title: "Purple Pen papel", output_file: None, settings: None };
    print_pdf_file(&job, &mut NoProgress).expect("lp aceitou os trabalhos");
    // Two jobs (Letter, then A4), "Purple Pen papel (1/2)" and "(2/2)": two files, written by the printer a moment
    // later (cups-pdf names them by the title).
    let inicio = std::time::Instant::now();
    let novos = loop {
        let novos: Vec<PathBuf> = std::fs::read_dir(&saidas)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Purple_Pen_papel")))
            .filter(|f| !antes.contains(f) && pp_pdf::page_sizes_of_file(f).is_ok_and(|s| !s.is_empty()))
            .collect();
        if novos.len() >= 2 || inicio.elapsed() > std::time::Duration::from_secs(60) {
            break novos;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    let mut papeis: Vec<(i64, i64)> = novos
        .iter()
        .map(|f| {
            let s = pp_pdf::page_sizes_of_file(f).unwrap()[0];
            let (w, h) = (s.width.round() as i64, s.height.round() as i64);
            (w.min(h), w.max(h))
        })
        .collect();
    papeis.sort_unstable();
    assert_eq!(papeis, vec![(595, 842), (612, 792)], "{novos:?}");
    for f in &novos {
        assert_eq!(lado_do_quadrado(f), 50, "a escala de {}", f.display());
    }
}
