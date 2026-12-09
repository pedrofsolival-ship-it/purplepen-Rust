//! Embedding of a TrueType font as a composite (Type0) font with Identity-H encoding: the text is written as
//! 2-byte glyph ids (CIDs equal to the glyph ids), the widths of the glyphs used go in the `/W` array and a
//! `/ToUnicode` map gives the text back to readers.
//!
//! This is the scheme of the C# writer (PDFsharp with `PdfFontEncoding.Unicode`), whose glyphs come from HarfBuzz.
//! Step 4.0 embeds the whole font file (`/FontFile2`); the C# code embeds a subset
//! (`PdfFontEmbedding.TryComputeSubset`, six random capitals before a plus sign in the font name).

use crate::error::{PdfError, PdfResult};
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Filter, Finish, Name, Pdf, Rect, Ref, Str};
use std::collections::BTreeMap;

/// The character collection of an Identity-H font.
const IDENTITY: SystemInfo<'static> = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };

/// A TrueType font being embedded: the font file and the glyphs used so far.
pub(crate) struct EmbeddedFont<'a> {
    data: &'a [u8],
    face: ttf_parser::Face<'a>,
    /// Glyph id to the characters it was used for (for `/ToUnicode`).
    used: BTreeMap<u16, Vec<char>>,
}

impl<'a> EmbeddedFont<'a> {
    /// Parses the first face of a TrueType file.
    pub(crate) fn parse(data: &'a [u8]) -> PdfResult<EmbeddedFont<'a>> {
        let face = ttf_parser::Face::parse(data, 0).map_err(|e| PdfError::Font(e.to_string()))?;
        if face.tables().glyf.is_none() {
            return Err(PdfError::Font("not a TrueType (glyf) font".to_string()));
        }
        Ok(EmbeddedFont { data, face, used: BTreeMap::new() })
    }

    /// The PostScript name of the font (`/BaseFont`), or `"Font"` when the name table has none.
    pub(crate) fn postscript_name(&self) -> String {
        self.face
            .names()
            .into_iter()
            .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
            .find_map(|n| n.to_string())
            .map(|s| s.chars().filter(|c| c.is_ascii_graphic() && !"[](){}<>/%".contains(*c)).collect::<String>())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Font".to_string())
    }

    /// Scales a value in font units to the 1000-unit glyph space of PDF.
    fn to_pdf_units(&self, value: f32) -> f32 {
        value * 1000.0 / f32::from(self.face.units_per_em())
    }

    /// The 2-byte big-endian glyph ids of `text`, one glyph per character through the `cmap` table (glyph 0 for
    /// characters the font lacks); records the glyphs as used.
    pub(crate) fn encode(&mut self, text: &str) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(text.len() * 2);
        for c in text.chars() {
            let glyph = self.face.glyph_index(c).map_or(0, |g| g.0);
            let chars = self.used.entry(glyph).or_default();
            if glyph != 0 && chars.is_empty() {
                chars.push(c);
            }
            bytes.extend_from_slice(&glyph.to_be_bytes());
        }
        bytes
    }

    /// Writes the font objects: the Type0 font at `type0`, then the CID font, the descriptor, the font file and
    /// the `/ToUnicode` map at the four following ids. Returns the next free id.
    pub(crate) fn write(&self, pdf: &mut Pdf, type0: Ref) -> PdfResult<Ref> {
        let cid = Ref::new(type0.get() + 1);
        let descriptor = Ref::new(type0.get() + 2);
        let file = Ref::new(type0.get() + 3);
        let to_unicode = Ref::new(type0.get() + 4);
        let name = self.postscript_name();
        let base_font = Name(name.as_bytes());

        pdf.type0_font(type0)
            .base_font(base_font)
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid)
            .to_unicode(to_unicode);

        let mut cid_font = pdf.cid_font(cid);
        cid_font
            .subtype(CidFontType::Type2)
            .base_font(base_font)
            .system_info(IDENTITY)
            .font_descriptor(descriptor)
            .cid_to_gid_map_predefined(Name(b"Identity"));
        let mut widths = cid_font.widths();
        for &glyph in self.used.keys() {
            let advance = self.face.glyph_hor_advance(ttf_parser::GlyphId(glyph)).unwrap_or(0);
            widths.consecutive(glyph, [self.to_pdf_units(f32::from(advance)).round()]);
        }
        widths.finish();
        cid_font.finish();

        let bbox = self.face.global_bounding_box();
        let mut flags = FontFlags::SYMBOLIC;
        if self.face.is_italic() {
            flags |= FontFlags::ITALIC;
        }
        let cap_height = self.face.capital_height().unwrap_or(self.face.ascender());
        pdf.font_descriptor(descriptor)
            .name(base_font)
            .flags(flags)
            .bbox(Rect::new(
                self.to_pdf_units(f32::from(bbox.x_min)),
                self.to_pdf_units(f32::from(bbox.y_min)),
                self.to_pdf_units(f32::from(bbox.x_max)),
                self.to_pdf_units(f32::from(bbox.y_max)),
            ))
            .italic_angle(self.face.italic_angle())
            .ascent(self.to_pdf_units(f32::from(self.face.ascender())))
            .descent(self.to_pdf_units(f32::from(self.face.descender())))
            .cap_height(self.to_pdf_units(f32::from(cap_height)))
            .stem_v(80.0)
            .font_file2(file);

        let compressed = crate::deflate(self.data)?;
        let length1 = i32::try_from(self.data.len()).map_err(|_| PdfError::Font("font file too large".to_string()))?;
        pdf.stream(file, &compressed).filter(Filter::FlateDecode).pair(Name(b"Length1"), length1);

        let mut cmap = UnicodeCmap::new(Name(b"Custom"), IDENTITY);
        for (&glyph, chars) in &self.used {
            if !chars.is_empty() {
                cmap.pair_with_multiple(glyph, chars.iter().copied());
            }
        }
        let cmap = crate::deflate(&cmap.finish())?;
        pdf.stream(to_unicode, &cmap).filter(Filter::FlateDecode);

        Ok(Ref::new(type0.get() + 5))
    }
}
