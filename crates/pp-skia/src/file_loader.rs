//! `Skia_FileLoader` (`SkiaFileLoader.cs`) and `SkiaFileLoaderProvider` (`SkiaGraphicsTarget.cs`): loads the
//! files that a map refers to (bitmap and OCAD templates).
//!
//! Differences from C#: [`FileLoader::load_map`] returns `None` when the map cannot be read, where
//! `InputOutput.ReadFile` throws (the trait of `pp-map` has no error channel); [`FileLoader::check_file_kind`]
//! reads the whole file instead of a stream.

use crate::bitmap::SkiaBitmap;
use pp_graphics::graphics_target::GraphicsBitmap;
use pp_map::map::{FileKind, FileLoader, FileLoaderProvider, Map};
use pp_map::ocad::io::{is_ocad_file, is_open_mapper_file, read_file};
use std::path::Path;
use std::sync::Arc;

/// The file loader of the Skia back end (`Skia_FileLoader`): finds files at their path or, failing that, in a
/// base directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkiaFileLoader {
    /// The directory searched for a file not found at its path (`basePath`).
    base_path: Option<String>,
}

impl SkiaFileLoader {
    /// A loader with a base directory (`new Skia_FileLoader(basePath)`).
    pub fn new(base_path: Option<&str>) -> SkiaFileLoader {
        SkiaFileLoader { base_path: base_path.map(str::to_string) }
    }

    /// The base directory.
    pub fn base_path(&self) -> Option<&str> {
        self.base_path.as_deref()
    }
}

impl FileLoader for SkiaFileLoader {
    /// `CheckFileKind`: missing, not readable, an OCAD or OpenMapper map, or another file.
    fn check_file_kind(&self, path: &str) -> FileKind {
        let Some(file_path) = self.search_for_file(path) else {
            return FileKind::DoesntExist;
        };
        match std::fs::read(&file_path) {
            Ok(bytes) if is_ocad_file(&bytes) || is_open_mapper_file(&bytes) => FileKind::OcadFile,
            Ok(_) => FileKind::OtherFile,
            Err(_) => FileKind::NotReadable,
        }
    }

    /// `LoadBitmap`: the file read into memory, then [`FileLoader::load_bitmap_from_data`].
    fn load_bitmap(&self, path: &str, _is_template: bool) -> Option<Box<dyn GraphicsBitmap>> {
        let file_path = self.search_for_file(path)?;
        let data = std::fs::read(file_path).ok()?;
        self.load_bitmap_from_data(&data)
    }

    /// `LoadBitmapFromData`: `new Skia_Bitmap(SKBitmap.Decode(data))` (format `Unknown`, 96 dpi); `None` when
    /// Skia cannot decode the data.
    fn load_bitmap_from_data(&self, data: &[u8]) -> Option<Box<dyn GraphicsBitmap>> {
        SkiaBitmap::decode(data).map(|bitmap| Box::new(bitmap) as Box<dyn GraphicsBitmap>)
    }

    /// `LoadMap`: a new map with the text metrics of the referencing map and a loader for the directory of the
    /// file; `None` when the file is not found or cannot be read.
    fn load_map(&self, path: &str, referencing_map: &Map) -> Option<Map> {
        let file_path = self.search_for_file(path)?;
        let directory = Path::new(&file_path).parent().map(|d| d.to_string_lossy().into_owned());
        let loader: Arc<dyn FileLoader> = Arc::new(SkiaFileLoader::new(directory.as_deref()));
        let mut map = Map::with_file_loader(Arc::clone(referencing_map.text_metrics_provider()), Some(loader));
        read_file(&file_path, &mut map).ok()?;
        Some(map)
    }

    /// `SearchForFile`: the path itself when the file exists, else the file name in the base directory.
    fn search_for_file(&self, path: &str) -> Option<String> {
        if path.contains('\0') {
            return None; // Invalid characters: the ArgumentException of C#.
        }
        if Path::new(path).is_file() {
            return Some(path.to_string());
        }
        let base_path = self.base_path.as_deref()?;
        let base_name = Path::new(path).file_name()?;
        let revised = Path::new(base_path).join(base_name);
        revised.is_file().then(|| revised.to_string_lossy().into_owned())
    }
}

/// Provides Skia file loaders (`SkiaFileLoaderProvider`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaFileLoaderProvider;

impl FileLoaderProvider for SkiaFileLoaderProvider {
    /// `GetFileLoaderForDirectory`.
    fn get_file_loader_for_directory(&self, path: &str) -> Arc<dyn FileLoader> {
        Arc::new(SkiaFileLoader::new(Some(path)))
    }
}
