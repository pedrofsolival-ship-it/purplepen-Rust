//! The fonts of a PDF document (the `PdfFontResolver` of `PdfGraphicsTarget.cs` and the font embedding of
//! PDFsharp with `PdfFontEncoding.Unicode` and `PdfFontEmbedding.TryComputeSubset`): every typeface that draws text
//! becomes a composite (Type0) font with Identity-H encoding, embedded as a subset made by the crate `subsetter`
//! (decision D29), with a `/ToUnicode` map that gives each glyph the first code point of its HarfBuzz cluster (the
//! `PdfGlyphSubstituter` of C#).
//!
//! Deviations from the C# code (documented here and on the items):
//! - the font data is the data of the Skia typeface that shaped the text (`SKTypeface.OpenStream`, with the face
//!   index of a collection), not the data found again by family name and style through the typeface cache as the
//!   C# `PdfFontResolver` does: that lookup exists only because PDFsharp asks for fonts by name, and it can only
//!   find the same face;
//! - the subset renumbers the glyphs (`subsetter` keeps only the glyphs used, numbered from 1 in the order of
//!   first use, `.notdef` being 0); the CIDs written in the content streams are these new glyph ids, with an
//!   identity `/CIDToGIDMap`. PDFsharp keeps the original glyph ids;
//! - the six capital letters of the subset tag are derived from a hash of the font name and of the glyphs
//!   used, so the same drawing gives the same file; PDFsharp draws them at random;
//! - a font with CFF outlines (`.otf`) is embedded as a CID-keyed CFF program (`/FontFile3` of subtype
//!   `/CIDFontType0C`, PDF 1.3) inside a `CIDFontType0` font;
//! - a typeface whose data is neither TrueType (`glyf`) nor CFF cannot be embedded: its glyphs are drawn as filled
//!   outlines by the graphics target (PDFsharp would fail).

use crate::error::{PdfError, PdfResult};
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Filter, Finish, Name, Pdf, Rect, Ref, Str};
use pp_skia::skia_safe as sk;
use std::collections::{BTreeMap, HashMap};
use subsetter::GlyphRemapper;

/// The character collection of an Identity-H font.
const IDENTITY: SystemInfo<'static> = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };

/// The kind of outlines of an embedded font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutlineKind {
    /// TrueType outlines (`glyf`): `/FontFile2`, `CIDFontType2`.
    TrueType,
    /// CFF outlines (`CFF `): `/FontFile3` of subtype `/CIDFontType0C`, `CIDFontType0`.
    Cff,
}

/// One font of the document.
pub(crate) struct DocumentFont {
    /// The Type0 font object; the four objects that follow it are allocated when the font is written.
    pub(crate) reference: Ref,
    /// The font file (the whole collection for a face of a `.ttc`).
    data: Vec<u8>,
    /// The index of the face in `data`.
    index: u32,
    /// The kind of outlines.
    kind: OutlineKind,
    /// The glyphs used, old id to new id (CID).
    remapper: GlyphRemapper,
    /// The text of each CID (the first code point of its cluster).
    to_unicode: BTreeMap<u16, char>,
}

/// The fonts of a document, by typeface.
#[derive(Default)]
pub(crate) struct FontRegistry {
    /// The fonts, in the order of first use.
    fonts: Vec<DocumentFont>,
    /// The index in `fonts` of each typeface (by Skia unique id), `None` for a typeface that cannot be embedded.
    by_typeface: HashMap<u32, Option<usize>>,
}

impl FontRegistry {
    /// The index of the font of a typeface, registered on first use with a new object id from `allocate`; `None`
    /// when the typeface cannot be embedded.
    pub(crate) fn font_of(&mut self, typeface: &sk::Typeface, allocate: impl FnOnce() -> Ref) -> Option<usize> {
        let id = typeface.unique_id();
        if let Some(found) = self.by_typeface.get(&id) {
            return *found;
        }
        // Two typefaces of the same face (the same font file and face index, for example one made again by the font
        // fallback) are one font, as in the C# PDF where PDFsharp embeds a face once.
        let Some((data, index)) = typeface.to_font_bytes() else {
            self.by_typeface.insert(id, None);
            return None;
        };
        if let Some(found) = self.fonts.iter().position(|f| f.index == index && f.data == data) {
            self.by_typeface.insert(id, Some(found));
            return Some(found);
        }
        let entry = Some((data, index)).and_then(|(data, index)| {
            let kind = outline_kind(&data, index)?;
            Some(DocumentFont {
                reference: allocate(),
                data,
                index,
                kind,
                remapper: GlyphRemapper::new(),
                to_unicode: BTreeMap::new(),
            })
        });
        let index = entry.map(|font| {
            self.fonts.push(font);
            self.fonts.len() - 1
        });
        self.by_typeface.insert(id, index);
        index
    }

    /// The Type0 font object of a font.
    pub(crate) fn reference(&self, font: usize) -> Option<Ref> {
        self.fonts.get(font).map(|f| f.reference)
    }

    /// Records a glyph (old id) as used by a font, with the text it stands for, and returns its CID. The text of
    /// a glyph is the first one recorded (`PdfGlyphSubstituter`: the first code point of the cluster).
    pub(crate) fn use_glyph(&mut self, font: usize, glyph: u16, text: Option<char>) -> Option<u16> {
        let font = self.fonts.get_mut(font)?;
        let cid = font.remapper.remap(glyph);
        if let Some(c) = text.filter(|&c| c != '\0') {
            font.to_unicode.entry(cid).or_insert(c);
        }
        Some(cid)
    }

    /// Writes every font: for each, the Type0 font at its reference and the CID font, the descriptor, the font
    /// program and the `/ToUnicode` map at four ids from `allocate`.
    pub(crate) fn write(&self, pdf: &mut Pdf, mut allocate: impl FnMut() -> Ref) -> PdfResult<()> {
        for font in &self.fonts {
            let refs = [allocate(), allocate(), allocate(), allocate()];
            font.write(pdf, refs)?;
        }
        Ok(())
    }
}

/// The kind of outlines of a face, `None` when it has neither TrueType nor CFF outlines.
fn outline_kind(data: &[u8], index: u32) -> Option<OutlineKind> {
    let face = ttf_parser::Face::parse(data, index).ok()?;
    let tables = face.tables();
    if tables.glyf.is_some() {
        Some(OutlineKind::TrueType)
    } else if tables.cff.is_some() {
        Some(OutlineKind::Cff)
    } else {
        None
    }
}

/// The PostScript name of a face for `/BaseFont`: the name table entry with only the characters allowed in a PDF
/// name, or `"Font"`.
fn postscript_name(face: &ttf_parser::Face<'_>) -> String {
    face.names()
        .into_iter()
        .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
        .find_map(|n| n.to_string())
        .map(|s| s.chars().filter(|c| c.is_ascii_graphic() && !"[](){}<>/%#".contains(*c)).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Font".to_string())
}

/// The six capital letters of the subset tag (deviation: derived from the name and the glyphs, FNV-1a, instead of
/// the random letters of PDFsharp).
fn subset_tag(name: &str, glyphs: impl Iterator<Item = u16>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |b: u8| {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    };
    name.bytes().for_each(&mut feed);
    for g in glyphs {
        g.to_be_bytes().into_iter().for_each(&mut feed);
    }
    (0..6)
        .map(|i| {
            let letter = ((hash >> (i * 10)) % 26) as u8;
            char::from(b'A' + letter)
        })
        .collect()
}

impl DocumentFont {
    /// Writes the Type0 font at `self.reference` and the CID font, descriptor, font program and `/ToUnicode` map
    /// at `refs`.
    fn write(&self, pdf: &mut Pdf, refs: [Ref; 4]) -> PdfResult<()> {
        let [cid_ref, descriptor_ref, file_ref, to_unicode_ref] = refs;
        let face = ttf_parser::Face::parse(&self.data, self.index).map_err(|e| PdfError::Font(e.to_string()))?;
        let units = f32::from(face.units_per_em().max(1));
        let to_pdf = |v: f32| v * 1000.0 / units;

        let name = postscript_name(&face);
        let base = format!("{}+{name}", subset_tag(&name, self.remapper.remapped_gids()));
        let type0_base = match self.kind {
            OutlineKind::TrueType => base.clone(),
            OutlineKind::Cff => format!("{base}-Identity-H"),
        };

        let subset = subsetter::subset(&self.data, self.index, &self.remapper)
            .map_err(|e| PdfError::Font(format!("subset of {name}: {e}")))?;

        pdf.type0_font(self.reference)
            .base_font(Name(type0_base.as_bytes()))
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid_ref)
            .to_unicode(to_unicode_ref);

        let mut cid_font = pdf.cid_font(cid_ref);
        cid_font
            .subtype(match self.kind {
                OutlineKind::TrueType => CidFontType::Type2,
                OutlineKind::Cff => CidFontType::Type0,
            })
            .base_font(Name(base.as_bytes()))
            .system_info(IDENTITY)
            .font_descriptor(descriptor_ref);
        if self.kind == OutlineKind::TrueType {
            cid_font.cid_to_gid_map_predefined(Name(b"Identity"));
        }
        let mut widths = cid_font.widths();
        for (cid, old) in self.remapper.remapped_gids().enumerate() {
            let advance = face.glyph_hor_advance(ttf_parser::GlyphId(old)).unwrap_or(0);
            let cid = u16::try_from(cid).map_err(|_| PdfError::Font("too many glyphs".to_string()))?;
            widths.consecutive(cid, [to_pdf(f32::from(advance)).round()]);
        }
        widths.finish();
        cid_font.finish();

        let bbox = face.global_bounding_box();
        let mut flags = FontFlags::SYMBOLIC;
        if face.is_italic() {
            flags |= FontFlags::ITALIC;
        }
        let cap_height = face.capital_height().unwrap_or(face.ascender());
        let mut descriptor = pdf.font_descriptor(descriptor_ref);
        descriptor
            .name(Name(base.as_bytes()))
            .flags(flags)
            .bbox(Rect::new(
                to_pdf(f32::from(bbox.x_min)),
                to_pdf(f32::from(bbox.y_min)),
                to_pdf(f32::from(bbox.x_max)),
                to_pdf(f32::from(bbox.y_max)),
            ))
            .italic_angle(face.italic_angle())
            .ascent(to_pdf(f32::from(face.ascender())))
            .descent(to_pdf(f32::from(face.descender())))
            .cap_height(to_pdf(f32::from(cap_height)))
            .stem_v(80.0);
        match self.kind {
            OutlineKind::TrueType => descriptor.font_file2(file_ref),
            OutlineKind::Cff => descriptor.font_file3(file_ref),
        };
        descriptor.finish();

        match self.kind {
            OutlineKind::TrueType => {
                let length1 = i32::try_from(subset.len()).map_err(|_| PdfError::Font("font too large".to_string()))?;
                pdf.stream(file_ref, &crate::deflate(&subset)?)
                    .filter(Filter::FlateDecode)
                    .pair(Name(b"Length1"), length1);
            }
            OutlineKind::Cff => {
                let raw = ttf_parser::RawFace::parse(&subset, 0).map_err(|e| PdfError::Font(e.to_string()))?;
                let cff = raw
                    .table(ttf_parser::Tag::from_bytes(b"CFF "))
                    .ok_or_else(|| PdfError::Font(format!("no CFF table in the subset of {name}")))?;
                pdf.stream(file_ref, &crate::deflate(cff)?)
                    .filter(Filter::FlateDecode)
                    .pair(Name(b"Subtype"), Name(b"CIDFontType0C"));
            }
        }

        let mut cmap = UnicodeCmap::new(Name(b"Custom"), IDENTITY);
        for (&cid, &c) in &self.to_unicode {
            cmap.pair(cid, c);
        }
        pdf.stream(to_unicode_ref, &crate::deflate(&cmap.finish())?).filter(Filter::FlateDecode);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subset_tag_is_six_capitals() {
        let tag = subset_tag("Roboto-Regular", [0u16, 5, 9].into_iter());
        assert_eq!(tag.len(), 6);
        assert!(tag.chars().all(|c| c.is_ascii_uppercase()));
        assert_eq!(tag, subset_tag("Roboto-Regular", [0u16, 5, 9].into_iter()));
        assert_ne!(tag, subset_tag("Roboto-Regular", [0u16, 5, 10].into_iter()));
    }
}
