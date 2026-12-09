//! `AuthorityCodeHandler` of `MapModel/Projections/AuthorityCodeHandler.cs`: the table of the authority codes
//! (such as `EPSG:2000`) and their Proj4 strings.
//!
//! The table is `AuthorityCodeToProj4.ds` of the C# project (the deflate-compressed `AuthorityCodeToProj4.txt`,
//! generated from a PostGIS 1.5 database), copied to `data/` and embedded with `include_bytes!`. It is read on first
//! use, once for the program (`Lazy<AuthorityCodeHandler>` of C#). A line is an authority code and a Proj4 string
//! separated by a tab; empty lines, blank lines and lines that start with `#` are ignored, and so is a line that
//! does not have exactly two parts. A later line replaces an earlier one with the same code.

use flate2::read::DeflateDecoder;
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

/// The compressed table.
static AUTHORITY_CODES_DS: &[u8] = include_bytes!("../../data/AuthorityCodeToProj4.ds");

/// The one table of authority codes (`AuthorityCodeHandler`).
#[derive(Debug)]
pub struct AuthorityCodeHandler {
    /// The Proj4 string of each authority code (`_authorityCodeToProjectionInfo`).
    authority_code_to_projection_info: HashMap<String, String>,
}

impl AuthorityCodeHandler {
    /// The one and only handler (`Instance`), created on first use. An embedded table that cannot be
    /// decompressed gives an empty handler.
    pub fn instance() -> &'static AuthorityCodeHandler {
        static INSTANCE: OnceLock<AuthorityCodeHandler> = OnceLock::new();
        INSTANCE.get_or_init(AuthorityCodeHandler::read_default)
    }

    /// The Proj4 string of an authority code or name, `None` when it is not in the table (the indexer of C#,
    /// which returns `null`).
    pub fn get(&self, authority_code_or_name: &str) -> Option<&str> {
        self.authority_code_to_projection_info.get(authority_code_or_name).map(String::as_str)
    }

    /// The number of codes in the table.
    pub fn len(&self) -> usize {
        self.authority_code_to_projection_info.len()
    }

    /// Whether the table is empty.
    pub fn is_empty(&self) -> bool {
        self.authority_code_to_projection_info.is_empty()
    }

    /// Decompresses and reads the embedded table (`ReadDefault`).
    fn read_default() -> AuthorityCodeHandler {
        let mut text = Vec::new();
        let mut decoder = DeflateDecoder::new(AUTHORITY_CODES_DS);
        // On an error keep what was read, as far as it is text.
        let _ = decoder.read_to_end(&mut text);
        AuthorityCodeHandler::from_text(&String::from_utf8_lossy(&text))
    }

    /// Reads the lines of a table (`ReadFromStream`).
    fn from_text(text: &str) -> AuthorityCodeHandler {
        let mut map = HashMap::new();
        // The reader of C# skips the byte order mark.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for line in text.lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.splitn(3, '\t').collect();
            if let [code, proj4] = parts.as_slice() {
                map.insert((*code).to_string(), (*proj4).to_string());
            }
        }
        AuthorityCodeHandler { authority_code_to_projection_info: map }
    }
}
