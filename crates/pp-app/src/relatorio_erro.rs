//! The error report after a failure of the program, in place of the `StatisticsReporter` of C#.
//!
//! The C# program posts its reports to the server of the original Purple Pen (`monitor.purple-pen.org`, over HTTP). This
//! program does not: it is not that program, and the report holds details of the computer. When the user leaves "Send
//! error report" checked in the crash dialog and chooses "Continue Working" or "Restart":
//! 1. the report is written to a file of its own (`PurplePen-rs/Reports/<date>-<process>.md` in the local data folder
//!    of the user, see [`crate::recuperacao::pasta_raiz`]; `PP_RELATORIOS` replaces the folder);
//! 2. the browser opens the page of a new issue of the GitHub repository of this program, with the title and the text
//!    of the report filled in. Nothing is sent until the user reviews the text and submits it there.
//!
//! The text of a long report is cut to fit the address of the page (GitHub refuses very long addresses); the issue
//! then says so and names the file, which the user can attach.

use crate::recuperacao;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The page of a new issue of the repository of this program.
pub const NOVA_ISSUE: &str = "https://github.com/pedrofsolival-ship-it/purplepen-Rust/issues/new";

/// The longest address of the page of a new issue (GitHub answers 414 above some 8 KB).
pub const MAXIMO_URL: usize = 7500;

/// A report of a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relatorio {
    /// The version of the program.
    pub versao: String,
    /// The operating system and the architecture.
    pub sistema: String,
    /// The message of the failure.
    pub mensagem: String,
    /// Where it happened (`file:line:column`), when known.
    pub local: String,
    /// The message, the place and the backtrace ("View Error Details...").
    pub detalhes: String,
    /// What the user wrote in the dialog.
    pub descricao: String,
}

impl Relatorio {
    /// The report of a failure of this process, with the description of the user.
    pub fn novo(falha: &crate::falhas::Falha, descricao: &str) -> Relatorio {
        Relatorio {
            versao: env!("CARGO_PKG_VERSION").to_string(),
            sistema: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            mensagem: falha.mensagem.clone(),
            local: falha.local.clone(),
            detalhes: falha.texto.clone(),
            descricao: descricao.trim().to_string(),
        }
    }

    /// The title of the issue: the message, at most 100 characters, on one line.
    pub fn titulo(&self) -> String {
        let linha = self.mensagem.lines().next().unwrap_or("").trim();
        let curta: String = linha.chars().take(100).collect();
        let reticencias = if linha.chars().count() > 100 { "..." } else { "" };
        format!("Falha: {curta}{reticencias}")
    }

    /// The text of the report (Markdown), with `detalhes` as the details.
    fn texto_com(&self, detalhes: &str, nota: &str) -> String {
        let descricao = match self.descricao.trim() {
            "" => "(sem descrição)",
            d => d,
        };
        let local = if self.local.is_empty() { String::new() } else { format!("\nem `{}`", self.local) };
        format!(
            "**Versão:** {} ({})\n\n### O que estava a fazer\n\n{descricao}\n\n### Erro\n\n{}{local}\n\n### Detalhes\n\n```\n{}\n```\n{nota}",
            self.versao,
            self.sistema,
            self.mensagem,
            detalhes.trim_end()
        )
    }

    /// The whole text of the report, as written to its file.
    pub fn texto(&self) -> String {
        self.texto_com(&self.detalhes, "")
    }

    /// The address of the page of a new issue with the report, at most [`MAXIMO_URL`] long: when the whole report does
    /// not fit, the details are cut, line by line from the end, and the text says that the whole report is in the file
    /// `ficheiro` (only its name: the folder may name the user).
    pub fn url_issue(&self, ficheiro: Option<&Path>) -> String {
        let url = |texto: &str| format!("{NOVA_ISSUE}?title={}&body={}", codificar(&self.titulo()), codificar(texto));
        let inteiro = url(&self.texto());
        if inteiro.len() <= MAXIMO_URL {
            return inteiro;
        }
        let nome = ficheiro.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        let nota = match nome {
            Some(n) => format!(
                "\n_Os detalhes foram cortados. O relatório completo está no ficheiro `{n}`, na pasta de relatórios do Purple Pen: pode anexá-lo a esta issue._\n"
            ),
            None => "\n_Os detalhes foram cortados._\n".to_string(),
        };
        let linhas: Vec<&str> = self.detalhes.lines().collect();
        let mut n = linhas.len();
        loop {
            let candidato = url(&self.texto_com(&format!("{}\n...", linhas[..n].join("\n")), &nota));
            if candidato.len() <= MAXIMO_URL || n == 0 {
                return candidato;
            }
            n -= 1;
        }
    }

    /// Writes the report to a new file under `raiz`; `None` when it could not be written.
    pub fn gravar(&self, raiz: &Path) -> Option<PathBuf> {
        std::fs::create_dir_all(raiz).ok()?;
        let nome = format!("{}-{}.md", recuperacao::carimbo(SystemTime::now()), std::process::id());
        let ficheiro = raiz.join(nome);
        let texto = format!("# {}\n\n{}", self.titulo(), self.texto());
        std::fs::write(&ficheiro, texto).ok()?;
        Some(ficheiro)
    }
}

/// The folder of the reports: `PP_RELATORIOS`, else `PurplePen-rs/Reports` in the local data folder of the user.
pub fn pasta_relatorios() -> PathBuf {
    if let Some(p) = std::env::var_os("PP_RELATORIOS").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    recuperacao::pasta_de_dados_locais().join("PurplePen-rs").join("Reports")
}

/// Writes the report of a failure and opens the page of a new issue with it (see the module). Never fails: a report
/// that cannot be written still opens the page.
pub fn comunicar(falha: &crate::falhas::Falha, descricao: &str) {
    let relatorio = Relatorio::novo(falha, descricao);
    let ficheiro = relatorio.gravar(&pasta_relatorios());
    crate::servicos::abrir_url(&relatorio.url_issue(ficheiro.as_deref()));
}

/// Percent-encodes a text for the query of an address (RFC 3986: everything but the unreserved characters).
pub fn codificar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len() * 3);
    for &b in texto.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            saida.push(char::from(b));
        } else {
            saida.push_str(&format!("%{b:02X}"));
        }
    }
    saida
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod testes {
    use super::*;

    fn relatorio(detalhes: &str) -> Relatorio {
        Relatorio {
            versao: "0.2.2".into(),
            sistema: "linux x86_64".into(),
            mensagem: "Attempted to divide by zero.".into(),
            local: "crates/x.rs:1:2".into(),
            detalhes: detalhes.into(),
            descricao: "  Cliquei em Crash.\n".into(),
        }
    }

    #[test]
    fn codificar_so_deixa_os_caracteres_nao_reservados() {
        assert_eq!(codificar("a b&c=d/é~"), "a%20b%26c%3Dd%2F%C3%A9~");
    }

    #[test]
    fn o_texto_tem_a_versao_a_descricao_o_erro_e_os_detalhes() {
        let r = relatorio("Attempted to divide by zero.\n   at crates/x.rs:1:2\n\npilha");
        let t = r.texto();
        assert!(t.starts_with("**Versão:** 0.2.2 (linux x86_64)"), "{t}");
        assert!(t.contains("### O que estava a fazer\n\nCliquei em Crash.\n"), "{t}");
        assert!(t.contains("Attempted to divide by zero.\nem `crates/x.rs:1:2`"), "{t}");
        assert!(t.contains("```\nAttempted to divide by zero.\n   at crates/x.rs:1:2\n\npilha\n```"), "{t}");
        assert_eq!(r.titulo(), "Falha: Attempted to divide by zero.");
        let longo = Relatorio { mensagem: "x".repeat(150), ..r };
        assert_eq!(longo.titulo().chars().count(), "Falha: ".len() + 100 + 3);
    }

    #[test]
    fn o_endereco_curto_leva_o_relatorio_inteiro() {
        let r = relatorio("pilha curta");
        let url = r.url_issue(None);
        assert!(url.starts_with(&format!("{NOVA_ISSUE}?title=Falha%3A%20Attempted")), "{url}");
        assert!(url.contains(&format!("&body={}", codificar(&r.texto()))));
    }

    #[test]
    fn um_relatorio_longo_e_cortado_e_nomeia_so_o_ficheiro() {
        let detalhes: String = (0..2000).map(|i| format!("   {i}: pp_core::algo::muito::comprido\n")).collect();
        let r = relatorio(&detalhes);
        let url = r.url_issue(Some(Path::new("/home/maria/.local/share/PurplePen-rs/Reports/20261211-1.md")));
        assert!(url.len() <= MAXIMO_URL, "{}", url.len());
        assert!(url.contains(&codificar("20261211-1.md")));
        assert!(!url.contains("maria"), "the folder of the user is not in the issue");
        assert!(url.contains(&codificar("   0: pp_core")), "the first lines of the details are kept");
        assert!(!url.contains(&codificar("1999: pp_core")), "the last lines are cut");
    }

    #[test]
    fn gravar_escreve_o_relatorio_inteiro() {
        let raiz = std::env::temp_dir().join(format!("pp-relatorios-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let r = relatorio("pilha");
        let ficheiro = r.gravar(&raiz).unwrap();
        assert_eq!(ficheiro.extension().unwrap(), "md");
        let texto = std::fs::read_to_string(&ficheiro).unwrap();
        assert!(texto.starts_with("# Falha: Attempted to divide by zero.\n\n**Versão:**"), "{texto}");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
