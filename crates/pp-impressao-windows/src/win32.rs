//! The calls to Windows.

use crate::papel::{Pagina, Papel};
use crate::{Definicoes, Erro};
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_CANCELLED, ERROR_PRINT_CANCELLED, HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, COLORONCOLOR, CreateDCW, DEVMODEW, DIB_RGB_COLORS, DM_FORMNAME, DM_IN_BUFFER,
    DM_IN_PROMPT, DM_ORIENTATION, DM_OUT_BUFFER, DM_PAPERLENGTH, DM_PAPERSIZE, DM_PAPERWIDTH, DMORIENT_LANDSCAPE,
    DMORIENT_PORTRAIT, DMPAPER_USER, DeleteDC, GetDeviceCaps, HDC, LOGPIXELSX, LOGPIXELSY, PHYSICALOFFSETX,
    PHYSICALOFFSETY, ResetDCW, SRCCOPY, SetStretchBltMode, StretchDIBits,
};
use windows_sys::Win32::Graphics::Printing::{
    ClosePrinter, DocumentPropertiesW, EnumPrintersW, GetDefaultPrinterW, OpenPrinterW, PRINTER_ENUM_CONNECTIONS,
    PRINTER_ENUM_LOCAL, PRINTER_HANDLE, PRINTER_INFO_4W,
};
use windows_sys::Win32::Storage::Xps::{
    AbortDoc, DC_PAPERS, DC_PAPERSIZE, DOCINFOW, DeviceCapabilitiesW, EndDoc, EndPage, StartDocW, StartPage,
};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IDOK};

/// A text of Windows, ended by a zero.
fn texto(s: impl AsRef<OsStr>) -> Vec<u16> {
    // A zero inside the text would end it early.
    s.as_ref().encode_wide().filter(|&c| c != 0).chain([0]).collect()
}

/// The error of the last function that failed on this thread; call it right after the function.
fn ultimo_erro(funcao: &'static str) -> Erro {
    let erro = std::io::Error::last_os_error();
    match erro.raw_os_error().map(|c| c as u32) {
        Some(ERROR_CANCELLED | ERROR_PRINT_CANCELLED) => Erro::Cancelado,
        _ => Erro::Sistema(funcao, erro.to_string()),
    }
}

/// The names of the printers of the system, and the default one.
pub fn impressoras() -> Result<(Vec<String>, Option<String>), Erro> {
    let quais = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut bytes, mut total) = (0u32, 0u32);
    let mut dados: Vec<u64> = Vec::new();
    // The list may grow between the two calls: a few more tries.
    for tentativa in 0.. {
        let capacidade = u32::try_from(dados.len() * 8).unwrap_or(0);
        let destino = if dados.is_empty() { null_mut() } else { dados.as_mut_ptr().cast::<u8>() };
        // SAFETY: `destino` has `capacidade` writable bytes, aligned to 8 (null when there are none).
        let feito = unsafe { EnumPrintersW(quais, null(), 4, destino, capacidade, &mut bytes, &mut total) };
        if feito != 0 {
            break;
        }
        if bytes <= capacidade || tentativa >= 5 {
            return Err(ultimo_erro("EnumPrinters"));
        }
        dados = vec![0; (bytes as usize).div_ceil(8)];
    }
    let total = (total as usize).min(dados.len() * 8 / size_of::<PRINTER_INFO_4W>());
    let mut nomes = Vec::with_capacity(total);
    for i in 0..total {
        // SAFETY: the function filled `total` structures at the start of `dados`, which is aligned for them, and their
        // names are texts ended by a zero inside `dados`.
        unsafe {
            let info = &*dados.as_ptr().cast::<PRINTER_INFO_4W>().add(i);
            nomes.push(ler_texto(info.pPrinterName));
        }
    }
    let mut tamanho = 0u32;
    // SAFETY: asks only for the size.
    unsafe { GetDefaultPrinterW(null_mut(), &mut tamanho) };
    let mut nome = vec![0u16; tamanho as usize];
    // SAFETY: `nome` has `tamanho` characters.
    let ha = tamanho > 0 && unsafe { GetDefaultPrinterW(nome.as_mut_ptr(), &mut tamanho) } != 0;
    // SAFETY: `nome` was filled with a text ended by a zero.
    let omissao = ha.then(|| unsafe { ler_texto(nome.as_ptr()) }).filter(|n| !n.is_empty());
    Ok((nomes, omissao))
}

/// Copies a text of Windows.
///
/// # Safety
/// `p` is null or points to a text ended by a zero.
unsafe fn ler_texto(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: every character up to the zero can be read, as the caller promises.
    let caracteres = unsafe {
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        std::slice::from_raw_parts(p, n)
    };
    OsString::from_wide(caracteres).to_string_lossy().into_owned()
}

/// A printer opened with `OpenPrinter`.
struct Impressora {
    nome: String,
    nome_w: Vec<u16>,
    handle: PRINTER_HANDLE,
}

impl Impressora {
    fn abrir(nome: &str) -> Result<Impressora, Erro> {
        let nome_w = texto(nome);
        let mut handle = PRINTER_HANDLE::default();
        // An empty name would open the print server.
        // SAFETY: the name ends with a zero and `handle` receives the result.
        if nome.is_empty() || unsafe { OpenPrinterW(nome_w.as_ptr(), &mut handle, null()) } == 0 {
            return Err(Erro::ImpressoraInvalida(nome.to_string()));
        }
        Ok(Impressora { nome: nome.to_string(), nome_w, handle })
    }

    /// `DocumentProperties`: the settings of the driver from `entrada` (or its own), changed by the user in its window
    /// when `janela` is given (the owner of the window, which may be null). `None` when the user cancels.
    fn propriedades(&self, entrada: Option<&Definicoes>, janela: Option<HWND>) -> Result<Option<Definicoes>, Erro> {
        let nome = self.nome_w.as_ptr();
        // SAFETY: the printer is open, the name ends with a zero; asks only for the size.
        let tamanho = unsafe { DocumentPropertiesW(null_mut(), self.handle, nome, null_mut(), null(), 0) };
        let tamanho = usize::try_from(tamanho).map_err(|_| Erro::ImpressoraInvalida(self.nome.clone()))?;
        let entrada = entrada.filter(|d| d.impressora == self.nome && valida(&d.dados));
        let mut dados = vec![0u64; tamanho.max(size_of::<DEVMODEW>()).div_ceil(8)];
        let mut modo = DM_OUT_BUFFER;
        if entrada.is_some() {
            modo |= DM_IN_BUFFER;
        }
        if janela.is_some() {
            modo |= DM_IN_PROMPT;
        }
        let origem = entrada.map_or(null(), |d| d.dados.as_ptr().cast::<DEVMODEW>());
        // SAFETY: `dados` has the size that the driver asked for, aligned; `origem` is null or a whole structure, with
        // the extra bytes that it declares (`valida`).
        let resultado = unsafe {
            let destino = dados.as_mut_ptr().cast::<DEVMODEW>();
            DocumentPropertiesW(janela.unwrap_or(null_mut()), self.handle, nome, destino, origem, modo)
        };
        if resultado < 0 || !valida(&dados) {
            return Err(ultimo_erro("DocumentProperties"));
        }
        // Without a window the result is IDOK too.
        Ok((resultado == IDOK).then(|| Definicoes { impressora: self.nome.clone(), dados }))
    }

    /// The number and the sides (tenths of a millimetre) of each paper size.
    fn tamanhos(&self) -> Vec<(i16, i32, i32)> {
        let nome = self.nome_w.as_ptr();
        // SAFETY: the name ends with a zero; without a buffer the function gives the number of items.
        let conta = |que| unsafe { DeviceCapabilitiesW(nome, null(), que, null_mut(), null()) };
        let (a, b) = (conta(DC_PAPERS), conta(DC_PAPERSIZE));
        if a <= 0 || a != b {
            return Vec::new();
        }
        // Room for more than was counted, in case the driver changes its mind.
        let espaco = a as usize * 2 + 16;
        let mut numeros = vec![0u16; espaco];
        let mut medidas = vec![POINT::default(); espaco];
        // SAFETY: each buffer has room for the items counted, of the type of its capability.
        let (n, m) = unsafe {
            (
                DeviceCapabilitiesW(nome, null(), DC_PAPERS, numeros.as_mut_ptr(), null()),
                DeviceCapabilitiesW(nome, null(), DC_PAPERSIZE, medidas.as_mut_ptr().cast(), null()),
            )
        };
        let quantos = usize::try_from(n.min(m)).unwrap_or(0);
        numeros.iter().zip(&medidas).take(quantos).map(|(&n, p)| (n as i16, p.x.min(p.y), p.x.max(p.y))).collect()
    }
}

impl Drop for Impressora {
    fn drop(&mut self) {
        // SAFETY: the printer was opened by `abrir` and is closed once.
        unsafe { ClosePrinter(self.handle) };
    }
}

/// A `DEVMODE` that holds as many bytes as it declares.
fn valida(dados: &[u64]) -> bool {
    dados.len() * 8 >= size_of::<DEVMODEW>() && {
        // SAFETY: there are enough bytes, aligned, and any bytes are a valid structure.
        let d = unsafe { &*dados.as_ptr().cast::<DEVMODEW>() };
        d.dmSize > 0 && usize::from(d.dmSize) + usize::from(d.dmDriverExtra) <= dados.len() * 8
    }
}

/// Opens the window of the driver of a printer, on `atuais` or on its own settings, and waits for it: the new
/// settings, `None` when the user cancels. Do not call it on the thread of the interface; the window belongs to the
/// window of this program that is in front, if any.
pub fn editar_definicoes(impressora: &str, atuais: Option<&Definicoes>) -> Result<Option<Definicoes>, Erro> {
    let _com = Com::iniciar();
    let impressora = Impressora::abrir(impressora)?;
    // SAFETY: neither function has preconditions; `processo` receives the result.
    let janela = unsafe {
        let janela = GetForegroundWindow();
        let mut processo = 0;
        GetWindowThreadProcessId(janela, &mut processo);
        if processo == std::process::id() { janela } else { null_mut() }
    };
    impressora.propriedades(atuais, Some(janela))
}

/// COM on this thread: some drivers use it in their windows.
struct Com(bool);

impl Com {
    fn iniciar() -> Com {
        // SAFETY: the pointer must be null; undone in `drop`, on the same thread (`Com` is not sent anywhere).
        Com(unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: one call for each successful `CoInitializeEx` of this thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// A print job. The calls go in this order: [`Trabalho::abrir`], [`Trabalho::comecar`], then for each page
/// [`Trabalho::comecar_pagina`], [`Trabalho::desenhar_faixa`] and [`Trabalho::acabar_pagina`], and at the end
/// [`Trabalho::acabar`]. A job dropped before its end is cancelled.
pub struct Trabalho {
    dc: HDC,
    impressora: Impressora,
    tamanhos: Vec<(i16, i32, i32)>,
    definicoes: Definicoes,
    pagina: Pagina,
    comecado: bool,
    _com: Com,
}

impl Trabalho {
    /// Opens the printer, with the settings of the user or its own.
    pub fn abrir(impressora: &str, definicoes: Option<&Definicoes>) -> Result<Trabalho, Erro> {
        let com = Com::iniciar();
        let impressora = Impressora::abrir(impressora)?;
        let definicoes = impressora
            .propriedades(definicoes, None)?
            .ok_or_else(|| Erro::ImpressoraInvalida(impressora.nome.clone()))?;
        // SAFETY: the name ends with a zero and the settings were filled by the driver.
        let dc = unsafe {
            CreateDCW(null(), impressora.nome_w.as_ptr(), null(), definicoes.dados.as_ptr().cast::<DEVMODEW>())
        };
        if dc.is_null() {
            return Err(Erro::ImpressoraInvalida(impressora.nome.clone()));
        }
        let tamanhos = impressora.tamanhos();
        let pagina = Pagina { largura: 0, altura: 0 };
        Ok(Trabalho { dc, impressora, tamanhos, definicoes, pagina, comecado: false, _com: com })
    }

    fn capacidade(&self, qual: u32) -> i32 {
        // SAFETY: `dc` is valid until `drop`.
        unsafe { GetDeviceCaps(self.dc, qual as i32) }
    }

    /// The resolution, in dots per inch: the higher of the two directions.
    pub fn resolucao(&self) -> i32 {
        self.capacidade(LOGPIXELSX).max(self.capacidade(LOGPIXELSY))
    }

    /// Starts the document. With `ficheiro` the printer writes there; without it, a printer that writes a file asks
    /// the user for its name now.
    pub fn comecar(&mut self, titulo: &str, ficheiro: Option<&Path>) -> Result<(), Erro> {
        let (titulo, ficheiro) = (texto(titulo), ficheiro.map(texto));
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: titulo.as_ptr(),
            lpszOutput: ficheiro.as_ref().map_or(null(), |f| f.as_ptr()),
            lpszDatatype: null(),
            fwType: 0,
        };
        // SAFETY: the texts of `info` end with a zero and live during the call.
        if unsafe { StartDocW(self.dc, &info) } <= 0 {
            return Err(ultimo_erro("StartDoc"));
        }
        self.comecado = true;
        Ok(())
    }

    /// Starts a page on paper of its size and orientation; the other settings stay those of the user.
    pub fn comecar_pagina(&mut self, pagina: Pagina) -> Result<(), Erro> {
        let mut pedidas = self.definicoes.clone();
        {
            // SAFETY: `definicoes` came from the driver (`valida`), and `pedidas` is a copy that nobody else uses.
            let d = unsafe { &mut *pedidas.dados.as_mut_ptr().cast::<DEVMODEW>() };
            d.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME);
            d.dmFields |= DM_PAPERSIZE | DM_ORIENTATION;
            // SAFETY: a printer uses this member of the union (the other is for screens); both are plain numbers.
            let p = unsafe { &mut d.Anonymous1.Anonymous1 };
            p.dmOrientation = if pagina.ao_baixo() { DMORIENT_LANDSCAPE as i16 } else { DMORIENT_PORTRAIT as i16 };
            match pagina.papel(&self.tamanhos) {
                Papel::Conhecido(numero) => p.dmPaperSize = numero,
                Papel::Outro(estreito, largo) => {
                    p.dmPaperSize = DMPAPER_USER as i16;
                    p.dmPaperWidth = estreito;
                    p.dmPaperLength = largo;
                    d.dmFields |= DM_PAPERLENGTH | DM_PAPERWIDTH;
                }
            }
        }
        // The driver checks the change and brings its own part of the settings into line.
        let aceites = self.impressora.propriedades(Some(&pedidas), None)?.unwrap_or(pedidas);
        // SAFETY: `dc` is a printer between two pages, and the settings were filled by its driver.
        if unsafe { ResetDCW(self.dc, aceites.dados.as_ptr().cast::<DEVMODEW>()) }.is_null() {
            return Err(ultimo_erro("ResetDC"));
        }
        // SAFETY: the document has begun, `dc` is valid.
        if unsafe { StartPage(self.dc) } <= 0 {
            return Err(ultimo_erro("StartPage"));
        }
        // SAFETY: as above. The pixels are repeated or left out, not mixed, as the script did.
        unsafe { SetStretchBltMode(self.dc, COLORONCOLOR) };
        self.pagina = pagina;
        Ok(())
    }

    /// Draws a band of the page, a 24-bit BMP file held in memory, over the whole width of the paper: it begins `topo`
    /// and ends `fundo` of the height of the page (from 0 to 1). The corner of the paper is the corner of the page: the
    /// margins that the printer cannot reach are taken out.
    pub fn desenhar_faixa(&mut self, bmp: &[u8], topo: f64, fundo: f64) -> Result<(), Erro> {
        let (info, pixeis) = ler_bmp(bmp).ok_or_else(|| Erro::Sistema("BMP", "Invalid page image".to_string()))?;
        let pontos = |centesimos: i32, dpi| f64::from(centesimos) / 100.0 * f64::from(self.capacidade(dpi));
        let largura = pontos(self.pagina.largura, LOGPIXELSX);
        let altura = pontos(self.pagina.altura, LOGPIXELSY);
        // The bottom of a band and the top of the next are the same number.
        let (y0, y1) = ((altura * topo).round() as i32, (altura * fundo).round() as i32);
        let (x, y) = (-self.capacidade(PHYSICALOFFSETX), y0 - self.capacidade(PHYSICALOFFSETY));
        let (w, h) = (info.bmiHeader.biWidth, info.bmiHeader.biHeight);
        // SAFETY: `ler_bmp` checked that `pixeis` has all the rows that `info` declares.
        let linhas = unsafe {
            let (bits, largura) = (pixeis.as_ptr().cast(), largura.round() as i32);
            StretchDIBits(self.dc, x, y, largura, y1 - y0, 0, 0, w, h, bits, &info, DIB_RGB_COLORS, SRCCOPY)
        };
        if linhas <= 0 { Err(ultimo_erro("StretchDIBits")) } else { Ok(()) }
    }

    /// Ends the page.
    pub fn acabar_pagina(&mut self) -> Result<(), Erro> {
        // SAFETY: `dc` is valid.
        if unsafe { EndPage(self.dc) } <= 0 { Err(ultimo_erro("EndPage")) } else { Ok(()) }
    }

    /// Ends the document: the printer has all of it.
    pub fn acabar(mut self) -> Result<(), Erro> {
        // SAFETY: `dc` is valid.
        if unsafe { EndDoc(self.dc) } <= 0 {
            return Err(ultimo_erro("EndDoc"));
        }
        self.comecado = false;
        Ok(())
    }
}

impl Drop for Trabalho {
    fn drop(&mut self) {
        // SAFETY: `dc` was made by `abrir` and is deleted once; a document that did not end is dropped by the spooler.
        unsafe {
            if self.comecado {
                AbortDoc(self.dc);
            }
            DeleteDC(self.dc);
        }
    }
}

/// The header and the pixels of a 24-bit BMP file without compression; `None` if it is another kind or incomplete.
fn ler_bmp(bmp: &[u8]) -> Option<(BITMAPINFO, &[u8])> {
    let u32_em = |i: usize| bmp.get(i..i + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
    let u16_em = |i: usize| bmp.get(i..i + 2).and_then(|b| b.try_into().ok()).map(u16::from_le_bytes);
    if !bmp.starts_with(b"BM") || u16_em(28)? != 24 || u32_em(30)? != 0 {
        return None;
    }
    let (largura, altura) = (i32::try_from(u32_em(18)?).ok()?, i32::try_from(u32_em(22)?).ok()?);
    if largura <= 0 || altura <= 0 {
        return None;
    }
    let bytes = (largura as usize * 3).div_ceil(4).checked_mul(4)?.checked_mul(altura as usize)?;
    let pixeis = bmp.get(u32_em(10)? as usize..)?.get(..bytes)?;
    let cabecalho = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: largura,
        biHeight: altura,
        biPlanes: 1,
        biBitCount: 24,
        ..Default::default()
    };
    Some((BITMAPINFO { bmiHeader: cabecalho, ..Default::default() }, pixeis))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn uma_impressora_que_nao_existe_e_invalida() {
        for nome in ["foobar", ""] {
            let erro = Erro::ImpressoraInvalida(nome.to_string());
            assert_eq!(Trabalho::abrir(nome, None).err(), Some(erro.clone()));
            assert_eq!(editar_definicoes(nome, None).err(), Some(erro));
        }
    }

    #[test]
    fn um_bmp_incompleto_e_recusado() {
        let mut bmp = b"BM".to_vec();
        bmp.resize(54, 0);
        bmp[10] = 54;
        bmp[18] = 3; // 3 x 2 pixels: rows of 12 bytes
        bmp[22] = 2;
        bmp[28] = 24;
        assert!(ler_bmp(&bmp).is_none(), "no pixels");
        bmp.resize(54 + 24, 0);
        let (info, pixeis) = ler_bmp(&bmp).unwrap();
        assert_eq!((info.bmiHeader.biWidth, info.bmiHeader.biHeight, pixeis.len()), (3, 2, 24));
        bmp[28] = 32;
        assert!(ler_bmp(&bmp).is_none(), "32 bits");
    }

    /// Every printer of the system can be opened, and its settings are accepted back.
    #[test]
    fn as_impressoras_do_sistema_abrem() {
        let (nomes, omissao) = impressoras().unwrap();
        assert!(omissao.is_none_or(|o| nomes.contains(&o)));
        for nome in nomes.iter().filter(|n| n.starts_with("Microsoft Print to PDF")) {
            let trabalho = Trabalho::abrir(nome, None).unwrap();
            assert!(trabalho.resolucao() > 0 && !trabalho.tamanhos.is_empty());
            let definicoes = trabalho.definicoes.clone();
            assert!(Trabalho::abrir(nome, Some(&definicoes)).is_ok());
        }
    }
}
