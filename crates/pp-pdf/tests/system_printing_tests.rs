//! Batch 5.6: the printing on a printer of the system (`pp_pdf::system_printing`), end to end, on the virtual
//! printer "Microsoft Print to PDF" only, which writes its PDF file into the temporary folder of the test
//! (`PrinterSettings.PrintToFile`). Every job goes through [`imprimir`], which refuses any other printer or a job
//! without an output file. A missing "Microsoft Print to PDF" fails the tests with the reason (they cannot run).
//!
//! These tests talk to the printing spooler of Windows: the file of the printer may appear a moment after the job
//! ends, so they wait for it (at most 60 s, see [`esperar_pdf`]). The tests of the progress without real time are in
//! `pp-skia/tests/progress_cancel_tests.rs`.

#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use pp_core::printing_abstractions::{PrintResult, PrintingError};
use pp_core::progress::ProgressSink;
use pp_graphics::geometry::SizeF;
use pp_pdf::system_printing::{PRINT_TO_PDF, PrintJob, installed_printers, print_pdf_file};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A folder of its own for a test.
fn pasta(nome: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("system-printing").join(nome);
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// A PDF file of two pages: Letter portrait and A4 landscape.
fn pdf_de_duas_paginas(pasta: &Path) -> PathBuf {
    let ficheiro = pasta.join("duas paginas.pdf");
    let mut writer = pp_pdf::PdfDocumentWriter::new(&ficheiro.to_string_lossy(), "duas paginas", false);
    for tamanho in [SizeF::new(8.5, 11.0), SizeF::new(11.69, 8.27)] {
        let target = writer.begin_page(tamanho).unwrap();
        writer.end_page(target).unwrap();
    }
    writer.save().unwrap();
    ficheiro
}

/// The only way the tests print: on "Microsoft Print to PDF", into a file of the temporary folder of the tests.
fn imprimir(pdf: &Path, saida: &Path, progresso: &mut dyn ProgressSink) -> PrintResult<()> {
    let impressoras = installed_printers().expect("the printers of the system cannot be listed");
    assert!(
        impressoras.names.iter().any(|n| n == PRINT_TO_PDF),
        "the printer \"{PRINT_TO_PDF}\" is not installed: the printing tests cannot run (printers: {:?})",
        impressoras.names
    );
    assert!(saida.starts_with(env!("CARGO_TARGET_TMPDIR")), "the output file must be in the temporary folder");
    let job = PrintJob {
        printer: PRINT_TO_PDF,
        pdf_path: pdf,
        title: "Purple Pen test",
        output_file: Some(saida),
        settings: None,
    };
    print_pdf_file(&job, progresso)
}

/// Waits until the file of the printer can be read by PDFium (the spooler may finish it after the job ends); its page
/// sizes in points.
fn esperar_pdf(ficheiro: &Path) -> Vec<SizeF> {
    let inicio = Instant::now();
    loop {
        if let Ok(tamanhos) = pp_pdf::page_sizes_of_file(ficheiro)
            && !tamanhos.is_empty()
        {
            return tamanhos;
        }
        assert!(inicio.elapsed() < Duration::from_secs(60), "the printer did not write {}", ficheiro.display());
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Records the progress and cancels at the update number `cancelar` (from 1).
#[derive(Default)]
struct Progresso {
    registo: Vec<String>,
    cancelar: Option<usize>,
}

impl ProgressSink for Progresso {
    fn show(&mut self, _known_duration: bool) {}
    fn update(&mut self, info: &str, fraction_done: f64) -> bool {
        self.registo.push(format!("{info} {fraction_done}"));
        self.cancelar == Some(self.registo.len())
    }
    fn end(&mut self) {}
}

#[test]
fn imprime_as_duas_paginas_com_os_seus_tamanhos_na_impressora_pdf() {
    let p = pasta("duas");
    let pdf = pdf_de_duas_paginas(&p);
    let saida = p.join("impresso.pdf");
    let mut progresso = Progresso::default();
    imprimir(&pdf, &saida, &mut progresso).unwrap();
    assert_eq!(
        vec![
            "Sending page 1 of 2 to Microsoft Print to PDF... 0".to_string(),
            "Sending page 2 of 2 to Microsoft Print to PDF... 0.5".to_string()
        ],
        progresso.registo
    );
    let tamanhos = esperar_pdf(&saida);
    assert_eq!(2, tamanhos.len());
    // Letter portrait, then A4 landscape (the sizes of the driver, within 2 points).
    let perto = |a: f32, b: f32| (a - b).abs() < 2.0;
    assert!(perto(tamanhos[0].width, 612.0) && perto(tamanhos[0].height, 792.0), "{:?}", tamanhos[0]);
    assert!(perto(tamanhos[1].width, 842.0) && perto(tamanhos[1].height, 595.0), "{:?}", tamanhos[1]);
}

#[test]
fn cancelar_na_segunda_pagina_nao_deixa_ficheiro() {
    let p = pasta("cancelar");
    let pdf = pdf_de_duas_paginas(&p);
    let saida = p.join("cancelado.pdf");
    let mut progresso = Progresso { cancelar: Some(2), ..Progresso::default() };
    assert_eq!(Err(PrintingError::Cancelled), imprimir(&pdf, &saida, &mut progresso));
    assert_eq!(2, progresso.registo.len());
    assert!(!saida.exists(), "the cancelled job left {}", saida.display());
    // Only the source PDF is left in the folder (the pages of the job are removed).
    let restantes: Vec<_> = std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(vec![std::ffi::OsString::from("duas paginas.pdf")], restantes);
}

#[test]
fn uma_impressora_que_nao_existe_e_uma_impressora_invalida() {
    let p = pasta("foobar");
    let pdf = pdf_de_duas_paginas(&p);
    // Not through `imprimir`: this job cannot reach any printer.
    let job =
        PrintJob { printer: "foobar", pdf_path: &pdf, title: "Purple Pen test", output_file: None, settings: None };
    assert_eq!(
        Err(PrintingError::InvalidPrinter("Settings to access printer 'foobar' are not valid.".to_string())),
        print_pdf_file(&job, &mut pp_core::progress::NoProgress)
    );
}

/// A PDF file of one Letter page (612 x 792 points) drawn by `content`, written by hand.
fn pdf_com_conteudo(pasta: &Path, content: &str) -> PathBuf {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for o in offsets {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes(),
    );
    let ficheiro = pasta.join("conteudo.pdf");
    std::fs::write(&ficheiro, pdf).unwrap();
    ficheiro
}

/// Finding M12: the page is sent in bands (a Letter page at 600 dpi has 9 bands of at most 16 MiB) and the job
/// draws each in its place: in the printed file the left half is black on every row (no white line between two
/// bands) and the right half white.
#[test]
fn a_pagina_impressa_em_faixas_nao_tem_falhas_entre_faixas() {
    let p = pasta("faixas");
    let pdf = pdf_com_conteudo(&p, "0 0 0 rg 0 0 306 792 re f");
    let saida = p.join("faixas-impresso.pdf");
    imprimir(&pdf, &saida, &mut Progresso::default()).unwrap();
    esperar_pdf(&saida);
    let dpi = 600.0;
    let pagina = pp_pdf::rasterize_page_of_file(&saida, 0, dpi).unwrap();
    let (w, h) = (pagina.width, pagina.height);
    let luz = |x: u32, y: u32| {
        let [r, g, b, _] = pagina.pixel(x, y).unwrap();
        (u32::from(r) + u32::from(g) + u32::from(b)) / 3
    };
    // Away from the edges of the paper and from the limit between the halves.
    for y in h / 50..h - h / 50 {
        for x in [w / 8, w / 4, w * 3 / 8] {
            assert!(luz(x, y) < 64, "a light pixel at ({x}, {y}) of the black half (page {w} x {h})");
        }
        for x in [w * 5 / 8, w * 3 / 4, w * 7 / 8] {
            assert!(luz(x, y) > 192, "a dark pixel at ({x}, {y}) of the white half (page {w} x {h})");
        }
    }
}
