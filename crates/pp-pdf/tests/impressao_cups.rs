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
    let job = PrintJob { printer: "qualquer", pdf_path: &origem, title: "ensaio", output_file: Some(&saida) };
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
    let job = PrintJob { printer: &nome, pdf_path: &origem, title: "Purple Pen ensaio", output_file: None };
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
    let job = PrintJob { printer: "nao-existe-pp", pdf_path: &origem, title: "ensaio", output_file: None };
    match print_pdf_file(&job, &mut NoProgress) {
        Err(PrintingError::Failed(texto)) => assert!(!texto.is_empty()),
        outro => panic!("esperado um erro do lp: {outro:?}"),
    }
}
