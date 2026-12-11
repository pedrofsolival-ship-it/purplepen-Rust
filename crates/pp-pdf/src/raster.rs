//! Reading and rasterizing PDF pages with PDFium (`PdfConversion` of the C# `PdfConverter`), through
//! `pdfium-render` bound at run time to the `pdfium.dll` of the C# build (decision D23).
//!
//! The library is found at [`pdfium_library_path`]: next to the running executable, else at the file named by
//! the environment variable `PP_PDFIUM_DLL` ([`PDFIUM_DLL_ENV`]), else in the `vendor` folder of the workspace. A
//! failure to bind it is not kept: the next operation tries again. PDFium is not thread-safe and `pdfium-render`
//! keeps its bindings in a process-wide cell, so the library is bound once per process and every operation of this
//! module holds one process-wide lock from loading the document to closing it (the `pdfiumLock` of the C# code).
//! Tests that run in parallel are therefore serialized here.
//!
//! A page is rendered as `PdfConversion.SavePng` and `RenderPage` do: the bitmap is `round(points * dpi / 72)`
//! pixels in each direction (`Math.Round`, to even), BGRA, filled with opaque white, and drawn by
//! `FPDF_RenderPageBitmap` with flags 0 (no annotations, no LCD text, no reversed byte order).

use crate::error::{PdfError, PdfResult};
use pdfium_render::prelude::{PdfBitmapFormat, PdfColor, PdfRenderConfig, Pdfium};
use pp_graphics::geometry::SizeF;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The environment variable that overrides the location of the PDFium library.
pub const PDFIUM_DLL_ENV: &str = "PP_PDFIUM_DLL";

/// A rendered page: straight RGBA bytes, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaBitmap {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

impl RgbaBitmap {
    /// The RGBA bytes of the pixel (x, y), or `None` outside the bitmap.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba.get(i..i + 4).and_then(|s| s.try_into().ok())
    }
}

/// The file name of the PDFium library.
#[cfg(windows)]
const PDFIUM_DLL_NAME: &str = "pdfium.dll";
/// The file name of the PDFium library (macOS). Compiled by the CI of macOS.
#[cfg(target_os = "macos")]
const PDFIUM_DLL_NAME: &str = "libpdfium.dylib";
/// The file name of the PDFium library (Linux and other Unix).
#[cfg(all(not(windows), not(target_os = "macos")))]
const PDFIUM_DLL_NAME: &str = "libpdfium.so";

/// The folder of the workspace copy under `vendor/pdfium`.
#[cfg(windows)]
const PDFIUM_VENDOR_DIR: &str = "win-x64";
/// The folder of the workspace copy under `vendor/pdfium` (macOS). Compiled by the CI of macOS.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const PDFIUM_VENDOR_DIR: &str = "mac-arm64";
/// The folder of the workspace copy under `vendor/pdfium` (macOS). Compiled by the CI of macOS.
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const PDFIUM_VENDOR_DIR: &str = "mac-x64";
/// The folder of the workspace copy under `vendor/pdfium` (Linux).
#[cfg(all(not(windows), not(target_os = "macos")))]
const PDFIUM_VENDOR_DIR: &str = "linux-x64";

/// The places where the PDFium library is looked for, in order (G4 review, I5; C#: `PDFiumCore` loads the
/// `pdfium.dll` of the folder of the application):
/// 1. `pdfium.dll` in the folder of the running executable (`exe_dir`), where an installed program keeps it;
/// 2. the file named by the environment variable [`PDFIUM_DLL_ENV`] (`PP_PDFIUM_DLL`), when set (`env`);
/// 3. the copy kept in the workspace (`vendor/pdfium/win-x64/pdfium.dll`, PDFium chromium/8100 of the C# build),
///    found from the source folder of this crate at compile time: for the tests and the development builds.
fn library_candidates(exe_dir: Option<&Path>, env: Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = exe_dir {
        candidates.push(dir.join(PDFIUM_DLL_NAME));
        // Packages of Linux and macOS keep the library elsewhere (batch 6.3).
        #[cfg(not(windows))]
        {
            candidates.push(dir.join("../share/purple-pen").join(PDFIUM_DLL_NAME));
            candidates.push(dir.join("../lib/purple-pen").join(PDFIUM_DLL_NAME));
            candidates.push(dir.join("../Resources").join(PDFIUM_DLL_NAME));
        }
    }
    if let Some(path) = env.filter(|p| !p.is_empty()) {
        candidates.push(PathBuf::from(path));
    }
    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(PDFIUM_VENDOR_DIR).join(PDFIUM_DLL_NAME),
    );
    candidates
}

/// The candidates of [`library_candidates`] for this process.
fn current_library_candidates() -> Vec<PathBuf> {
    let exe = std::env::current_exe().ok();
    library_candidates(exe.as_deref().and_then(Path::parent), std::env::var_os(PDFIUM_DLL_ENV))
}

/// The PDFium library used: the first of these that exists, else the last (the workspace copy, named in the error
/// when it cannot be bound):
/// 1. `pdfium.dll` next to the running executable;
/// 2. the file named by the environment variable [`PDFIUM_DLL_ENV`] (`PP_PDFIUM_DLL`);
/// 3. the copy kept in the workspace (`vendor/pdfium/win-x64/pdfium.dll`), for the tests and development builds.
pub fn pdfium_library_path() -> PathBuf {
    first_existing(current_library_candidates())
}

/// The first of `candidates` that is a file, else the last one.
fn first_existing(candidates: Vec<PathBuf>) -> PathBuf {
    let last = candidates.last().cloned().unwrap_or_default();
    candidates.into_iter().find(|p| p.is_file()).unwrap_or(last)
}

/// A value made on first successful use: a failure is not kept, so a later use tries again (a library that did
/// not exist may have been installed since).
struct RetryCell<T> {
    /// The value, once made.
    value: OnceLock<T>,
    /// Held while the value is being made, so that it is made once.
    making: Mutex<()>,
}

impl<T> RetryCell<T> {
    /// An empty cell.
    const fn new() -> RetryCell<T> {
        RetryCell { value: OnceLock::new(), making: Mutex::new(()) }
    }

    /// The value, made by `make` when there is none yet; the error of `make` otherwise (not kept).
    fn get_or_try_init<E>(&self, make: impl FnOnce() -> Result<T, E>) -> Result<&T, E> {
        if let Some(value) = self.value.get() {
            return Ok(value);
        }
        let _making = self.making.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(value) = self.value.get() {
            return Ok(value);
        }
        let value = make()?;
        Ok(self.value.get_or_init(|| value))
    }
}

/// The library, bound on first successful use.
static PDFIUM: RetryCell<Mutex<Pdfium>> = RetryCell::new();

/// Runs `f` with the library, holding the process-wide lock. When the library cannot be bound, the error names
/// the file tried, and the next call tries again.
pub(crate) fn with_pdfium<T>(f: impl FnOnce(&Pdfium) -> PdfResult<T>) -> PdfResult<T> {
    let mutex = PDFIUM.get_or_try_init(|| {
        let path = pdfium_library_path();
        Pdfium::bind_to_library(&path)
            .map(|bindings| Mutex::new(Pdfium::new(bindings)))
            .map_err(|e| PdfError::Pdfium(format!("cannot bind to {}: {e:?}", path.display())))
    })?;
    let pdfium = mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(&pdfium)
}

/// Converts an error of `pdfium-render`.
pub(crate) fn pdfium_error(context: &str) -> impl FnOnce(pdfium_render::prelude::PdfiumError) -> PdfError + '_ {
    move |e| PdfError::Pdfium(format!("{context}: {e:?}"))
}

/// The size in points of every page of a PDF held in memory.
pub fn page_sizes(pdf: &[u8]) -> PdfResult<Vec<SizeF>> {
    with_pdfium(|pdfium| {
        let document = pdfium.load_pdf_from_byte_slice(pdf, None).map_err(pdfium_error("load"))?;
        Ok(document.pages().iter().map(|page| SizeF::new(page.width().value, page.height().value)).collect())
    })
}

/// [`page_sizes`] of a PDF file.
pub fn page_sizes_of_file(path: &Path) -> PdfResult<Vec<SizeF>> {
    page_sizes(&std::fs::read(path)?)
}

/// Renders the page `page_index` (0-based) of a PDF held in memory at `dpi` dots per inch (1 to 100000, as the
/// C# `Convert`), on opaque white.
pub fn rasterize_page(pdf: &[u8], page_index: usize, dpi: f32) -> PdfResult<RgbaBitmap> {
    if !(1.0..=100_000.0).contains(&dpi) {
        return Err(PdfError::InvalidArgument(format!("Invalid value for dpi: {dpi}")));
    }
    with_pdfium(|pdfium| {
        let document = pdfium.load_pdf_from_byte_slice(pdf, None).map_err(pdfium_error("load"))?;
        let index = i32::try_from(page_index)
            .ok()
            .filter(|&i| i < document.pages().len())
            .ok_or_else(|| PdfError::InvalidArgument(format!("page {page_index} of {}", document.pages().len())))?;
        let page = document.pages().get(index).map_err(pdfium_error("page"))?;
        let to_pixels = |points: f32| (f64::from(points) * f64::from(dpi) / 72.0).round_ties_even() as i32;
        let (width, height) = (to_pixels(page.width().value), to_pixels(page.height().value));
        if width <= 0 || height <= 0 {
            return Err(PdfError::InvalidArgument(format!("empty page {page_index}")));
        }
        render_page(&page, width, height, |raw, stride| {
            let (w, h) = (width as usize, height as usize);
            let mut rgba = Vec::with_capacity(w * h * 4);
            for row in raw.chunks(stride).take(h) {
                for &[b, g, r, a] in row[..w * 4].as_chunks::<4>().0 {
                    rgba.extend_from_slice(&[r, g, b, a]);
                }
            }
            RgbaBitmap { width: width as u32, height: height as u32, rgba }
        })
    })
}

/// Renders a page into a BGRA bitmap of `width` x `height` pixels filled with opaque white
/// (`PdfConversion.RenderPage`: `FPDFBitmapFillRect` with white, then `FPDF_RenderPageBitmap` with flags 0), and
/// hands its rows (`raw`, `stride` bytes per row) to `f`. Must be called with the lock of [`with_pdfium`] held.
pub(crate) fn render_page<T>(
    page: &pdfium_render::prelude::PdfPage<'_>,
    width: i32,
    height: i32,
    f: impl FnOnce(&[u8], usize) -> T,
) -> PdfResult<T> {
    let config = PdfRenderConfig::new()
        .set_fixed_size(width, height)
        .set_format(PdfBitmapFormat::BGRA)
        .clear_before_rendering(true)
        .set_clear_color(PdfColor::WHITE)
        .render_form_data(true)
        .render_annotations(false)
        .set_reverse_byte_order(false);
    let bitmap = page.render_with_config(&config).map_err(pdfium_error("render"))?;
    let raw = bitmap.as_raw_bytes();
    let (w, h) = (width.max(0) as usize, height.max(0) as usize);
    let stride = raw.len() / h.max(1);
    if stride < w * 4 || raw.len() < stride * h {
        return Err(PdfError::Pdfium(format!("bitmap of {} bytes for {w} x {h}", raw.len())));
    }
    Ok(f(&raw, stride))
}

/// Renders the page `page_index` (0-based) of a PDF held in memory at `dpi` dots per inch on opaque white and writes
/// it to `destination` as a 24-bit BMP file with the resolution in its header (batch 5.6: the pages sent to a printer
/// of the system; BMP is written row by row without compression, so that a page at 600 dpi needs no second copy in
/// memory). Returns the size in pixels.
pub fn rasterize_page_to_bmp(pdf: &[u8], page_index: usize, dpi: f32, destination: &Path) -> PdfResult<(u32, u32)> {
    use std::io::Write;
    if !(1.0..=100_000.0).contains(&dpi) {
        return Err(PdfError::InvalidArgument(format!("Invalid value for dpi: {dpi}")));
    }
    with_pdfium(|pdfium| {
        let document = pdfium.load_pdf_from_byte_slice(pdf, None).map_err(pdfium_error("load"))?;
        let index = i32::try_from(page_index)
            .ok()
            .filter(|&i| i < document.pages().len())
            .ok_or_else(|| PdfError::InvalidArgument(format!("page {page_index} of {}", document.pages().len())))?;
        let page = document.pages().get(index).map_err(pdfium_error("page"))?;
        let to_pixels = |points: f32| (f64::from(points) * f64::from(dpi) / 72.0).round_ties_even() as i32;
        let (width, height) = (to_pixels(page.width().value), to_pixels(page.height().value));
        if width <= 0 || height <= 0 {
            return Err(PdfError::InvalidArgument(format!("empty page {page_index}")));
        }
        render_page(&page, width, height, |raw, stride| -> PdfResult<(u32, u32)> {
            let (w, h) = (width as usize, height as usize);
            let row_bytes = (w * 3).div_ceil(4) * 4;
            let image_bytes = row_bytes * h;
            let too_big = || PdfError::InvalidArgument(format!("page {page_index} too large: {w} x {h}"));
            let file_size = u32::try_from(54 + image_bytes).map_err(|_| too_big())?;
            let pixels_per_metre = (f64::from(dpi) / 0.0254).round() as u32;
            let mut header = Vec::with_capacity(54);
            header.extend_from_slice(b"BM");
            header.extend_from_slice(&file_size.to_le_bytes());
            header.extend_from_slice(&[0, 0, 0, 0]);
            header.extend_from_slice(&54u32.to_le_bytes());
            header.extend_from_slice(&40u32.to_le_bytes());
            header.extend_from_slice(&(width).to_le_bytes());
            header.extend_from_slice(&(height).to_le_bytes());
            header.extend_from_slice(&1u16.to_le_bytes());
            header.extend_from_slice(&24u16.to_le_bytes());
            header.extend_from_slice(&0u32.to_le_bytes());
            header.extend_from_slice(&u32::try_from(image_bytes).map_err(|_| too_big())?.to_le_bytes());
            header.extend_from_slice(&pixels_per_metre.to_le_bytes());
            header.extend_from_slice(&pixels_per_metre.to_le_bytes());
            header.extend_from_slice(&[0u8; 8]);
            let mut file = std::io::BufWriter::new(std::fs::File::create(destination)?);
            file.write_all(&header)?;
            let mut line = vec![0u8; row_bytes];
            // BMP rows go from the bottom up.
            for row in raw.chunks(stride).take(h).collect::<Vec<_>>().into_iter().rev() {
                for (out, &[b, g, r, _]) in line.as_chunks_mut::<3>().0.iter_mut().zip(row[..w * 4].as_chunks::<4>().0)
                {
                    *out = [b, g, r];
                }
                file.write_all(&line)?;
            }
            file.flush()?;
            Ok((width as u32, height as u32))
        })?
    })
}

/// [`rasterize_page`] of a PDF file.
pub fn rasterize_page_of_file(path: &Path, page_index: usize, dpi: f32) -> PdfResult<RgbaBitmap> {
    rasterize_page(&std::fs::read(path)?, page_index, dpi)
}

/// Whether PDFium can load a page (0-based) of a PDF file (`PdfDocumentWriter.TestReadingPage` without throwing).
pub fn can_read_page_of_file(path: &Path, page_index: usize) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    with_pdfium(|pdfium| {
        let document = pdfium.load_pdf_from_byte_slice(&bytes, None).map_err(pdfium_error("load"))?;
        let index = i32::try_from(page_index).map_err(|_| PdfError::InvalidArgument("page".to_string()))?;
        if index >= document.pages().len() {
            return Ok(false);
        }
        Ok(document.pages().get(index).is_ok())
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn library_is_looked_for_next_to_the_executable_then_in_the_variable_then_in_the_workspace() {
        let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium/win-x64/pdfium.dll");
        let candidates = library_candidates(Some(Path::new("C:/app")), Some("D:/lib/pdfium.dll".into()));
        assert_eq!(
            candidates,
            vec![PathBuf::from("C:/app/pdfium.dll"), PathBuf::from("D:/lib/pdfium.dll"), vendor.clone()]
        );
        // An empty variable is ignored, as an unset one.
        assert_eq!(library_candidates(None, Some("".into())), vec![vendor.clone()]);
        assert_eq!(library_candidates(None, None), vec![vendor.clone()]);
        // The first existing file wins; with none, the workspace copy is named.
        let missing = PathBuf::from("Z:/no/such/pdfium.dll");
        assert_eq!(first_existing(vec![missing.clone(), vendor.clone()]), vendor);
        assert_eq!(first_existing(vec![missing.clone()]), missing);
        // The workspace copy exists (the tests use it), and is found for this process: the test executable has no
        // pdfium.dll next to it.
        assert!(vendor.is_file());
        assert!(pdfium_library_path().is_file());
    }

    #[test]
    fn a_failure_to_bind_is_not_kept() {
        let cell: RetryCell<i32> = RetryCell::new();
        assert_eq!(cell.get_or_try_init(|| Err::<i32, &str>("missing")), Err("missing"));
        // Tried again, and kept once made.
        assert_eq!(cell.get_or_try_init(|| Ok::<i32, &str>(7)), Ok(&7));
        assert_eq!(cell.get_or_try_init(|| Err::<i32, &str>("not called")), Ok(&7));
    }

    #[cfg(not(windows))]
    #[test]
    fn library_is_looked_for_in_the_package_folders_outside_windows() {
        let vendor = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/pdfium")
            .join(PDFIUM_VENDOR_DIR)
            .join(PDFIUM_DLL_NAME);
        let app = Path::new("/opt/pp/bin");
        assert_eq!(
            library_candidates(Some(app), Some("/lib/x.so".into())),
            vec![
                app.join(PDFIUM_DLL_NAME),
                app.join("../share/purple-pen").join(PDFIUM_DLL_NAME),
                app.join("../lib/purple-pen").join(PDFIUM_DLL_NAME),
                app.join("../Resources").join(PDFIUM_DLL_NAME),
                PathBuf::from("/lib/x.so"),
                vendor.clone(),
            ]
        );
        assert_eq!(library_candidates(None, Some("".into())), vec![vendor]);
    }

    /// A PDF of one page of 72 x 36 points: the left half black, the right half white.
    fn half_black_pdf() -> Vec<u8> {
        let content = "0 0 0 rg 0 0 36 36 re f";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 72 36] /Contents 4 0 R >>".to_string(),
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
        pdf
    }

    /// PDFium is there: always on Windows (the workspace copy) and when `PP_EXIGIR_PDFIUM` is set (the CI of Linux
    /// and macOS); elsewhere a test that needs it is skipped, with a note, when the library is missing.
    fn pdfium_present(test: &str) -> bool {
        if cfg!(windows) || std::env::var_os("PP_EXIGIR_PDFIUM").is_some() || pdfium_library_path().is_file() {
            return true;
        }
        eprintln!("{test}: skipped, no PDFium library at {}", pdfium_library_path().display());
        false
    }

    #[test]
    fn a_page_is_rasterized_by_pdfium() {
        if !pdfium_present("a_page_is_rasterized_by_pdfium") {
            return;
        }
        let pdf = half_black_pdf();
        let sizes = page_sizes(&pdf).expect("page sizes");
        assert_eq!((sizes.len(), sizes[0].width, sizes[0].height), (1, 72.0, 36.0));
        let bitmap = rasterize_page(&pdf, 0, 144.0).expect("rasterized");
        assert_eq!((bitmap.width, bitmap.height), (144, 72));
        assert_eq!(bitmap.pixel(10, 36), Some([0, 0, 0, 255]), "the black half");
        assert_eq!(bitmap.pixel(130, 36), Some([255, 255, 255, 255]), "the white half");
        assert!(rasterize_page(&pdf, 1, 144.0).is_err(), "no second page");
    }
}
