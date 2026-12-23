//! The printing functions of Windows (`winspool.drv` and `gdi32.dll`), behind a safe interface: the list of the
//! printers, the settings of a printer chosen in the window of its driver, and a print job made of bitmaps.
//!
//! This is the only crate of the workspace with unsafe code, kept as small as possible: it knows nothing of maps, PDF
//! files or progress windows (see `pp_pdf::system_printing`). It replaces the PowerShell script that drove the Windows
//! Forms printing before; the order of the calls is the one of `System.Drawing.Printing.StandardPrintController`.
//!
//! On the other systems only [`Definicoes`], [`Erro`] and [`papel`] exist.

use std::fmt;

pub mod papel;
#[cfg(windows)]
mod win32;
#[cfg(windows)]
pub use win32::{Trabalho, editar_definicoes, impressoras};

/// An error of the printing functions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erro {
    /// The printer does not exist, or cannot be used: its name.
    ImpressoraInvalida(String),
    /// The user cancelled in a window of the printer (the name of the file of "Microsoft Print to PDF").
    Cancelado,
    /// A function failed: its name and the message of Windows.
    Sistema(&'static str, String),
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The message of the `InvalidPrinterException` of .NET.
            Erro::ImpressoraInvalida(nome) => write!(f, "Settings to access printer '{nome}' are not valid."),
            Erro::Cancelado => write!(f, "The printing was cancelled."),
            Erro::Sistema(funcao, mensagem) => write!(f, "{mensagem} ({funcao})"),
        }
    }
}

impl std::error::Error for Erro {}

/// The settings of a printer (tray, quality, two sides...): the `DEVMODE` that its driver filled, opaque here.
#[derive(Clone, PartialEq, Eq)]
pub struct Definicoes {
    /// The printer they belong to.
    impressora: String,
    /// The bytes, in words of 8 so that they are aligned for the structure.
    #[cfg_attr(not(windows), allow(dead_code))]
    dados: Vec<u64>,
}

impl Definicoes {
    /// The printer they belong to.
    pub fn impressora(&self) -> &str {
        &self.impressora
    }
}

impl fmt::Debug for Definicoes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Definicoes").field("impressora", &self.impressora).finish_non_exhaustive()
    }
}
