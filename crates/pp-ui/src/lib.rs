//! The Semi theme of Purple Pen for egui (batch 5.3): theme values read from the C# `App.axaml` overrides, the
//! fonts, the nine icons with their SVG outline reader and rasterizer, and the own controls in the Semi style.
//! The map viewer (batch 5.4) is in [`map_viewer`].
//! The gallery (`examples/pp-ui-galeria.rs`) shows all of it, in light and dark mode.

pub mod controlos;
pub mod cor;
pub mod exemplos;
pub mod icones;
pub mod map_viewer;
pub mod numero;
pub mod papel;
pub mod raster;
pub mod svg_path;
pub mod tema;
pub mod tokens;

pub use tema::{Cores, Modo, aplicar};
