//! Batch 6.0: the list of the printers of the system from a program without a console (the release build,
//! `windows_subsystem = "windows"`). The test starts itself again with `DETACHED_PROCESS` (no console, as the release
//! program), the copy lists the printers with [`installed_printers`] and writes the result to a file, and the test
//! reads the file: the virtual printer "Microsoft Print to PDF" of Windows is in the list.

#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use pp_pdf::system_printing::{PRINT_TO_PDF, installed_printers};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// The new process has no console (`DETACHED_PROCESS`), as a program of the subsystem "windows".
const DETACHED_PROCESS: u32 = 0x0000_0008;

/// The copy started by [`a_listagem_sem_consola_tem_as_impressoras_do_sistema`]: it does nothing in a normal run.
#[test]
fn listagem_do_processo_sem_consola() {
    let Some(saida) = std::env::var_os("PP_LISTAGEM_SAIDA") else { return };
    let texto = match installed_printers() {
        Ok(p) => p.names.join("\n"),
        Err(e) => format!("ERRO {e}"),
    };
    std::fs::write(saida, texto).unwrap();
}

#[test]
fn a_listagem_sem_consola_tem_as_impressoras_do_sistema() {
    let pasta = Path::new(env!("CARGO_TARGET_TMPDIR")).join("listagem-sem-consola");
    std::fs::create_dir_all(&pasta).unwrap();
    let saida = pasta.join("impressoras.txt");
    std::fs::write(&saida, "").unwrap();
    let estado = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "listagem_do_processo_sem_consola", "--test-threads=1"])
        .env("PP_LISTAGEM_SAIDA", &saida)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS)
        .status()
        .unwrap();
    assert!(estado.success(), "the copy without a console failed: {estado:?}");
    let texto = std::fs::read_to_string(&saida).unwrap();
    assert!(texto.lines().any(|n| n == PRINT_TO_PDF), "the printers listed without a console: {texto:?}");
}
