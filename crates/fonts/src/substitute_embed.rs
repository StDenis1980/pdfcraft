//! Embedding a stand-in program for simple fonts a document does not carry (Save as PDF/A).
//!
//! PDF/A asks that every font that draws be embedded (ISO 19005-2, 6.2.11.4.1). A document that
//! names Helvetica, Arial or Times without a program cannot be archived as it is. For each simple
//! Type 1 or TrueType font with a WinAnsi or MacRoman encoding and no program, the font dictionary
//! becomes a non-symbolic TrueType font that embeds a complete face, with the same encoding, the
//! same codes and a `/Widths` array read from that face (6.2.11.5 asks that the two agree). The
//! face is Liberation (metrically the same as Helvetica, Times and Courier) where the build has
//! craft-fonts' Latin set, else the bundled Inter, whose letters are wider or narrower: the text
//! keeps its codes and positions of lines, but its glyphs and spacing change, which the returned
//! [`Embedded`] records say so the user can be told.

use std::collections::HashMap;

use pdfcraft_cos::{Dict, Document, ObjRef, Object};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{LocationRef, Size},
    raw::TableProvider,
};

use crate::{CRAFT_FONTS, Std14, document_latin_fonts, pdf::Metrics};

/// One font the document did not carry, now embedded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Embedded {
    /// The `/BaseFont` the document named.
    pub name: String,
    /// The family of the face embedded in its place.
    pub family: String,
    /// Whether the face has the metrics of the font that was named, so nothing moves.
    pub same_metrics: bool,
}

struct Chosen {
    bytes: &'static [u8],
    family: &'static str,
    style: &'static str,
    same_metrics: bool,
}

/// Embeds a program in every simple font of `doc` that has none and can be given one. Fonts it
/// cannot handle (symbolic or CID-keyed fonts, other encodings, Type 3) are left as they were, and
/// remain for the PDF/A verifier to report.
pub fn embed_missing(doc: &mut Document) -> Vec<Embedded> {
    let mut out = Vec::new();
    let mut programs: HashMap<(usize, usize), Object> = HashMap::new();
    for number in doc.object_numbers() {
        let r = ObjRef::new(number, doc.generation(number));
        let object = doc.get(r);
        let Object::Dict(font) = &*object else { continue };
        if let Some(done) = embed_one(doc, font, r, &mut programs) {
            out.push(done);
        }
    }
    out
}

fn embed_one(doc: &mut Document, font: &Dict, at: ObjRef, programs: &mut HashMap<(usize, usize), Object>) -> Option<Embedded> {
    if font.name(b"Type") != Some(b"Font") || !matches!(font.name(b"Subtype"), Some(b"Type1" | b"TrueType" | b"MMType1")) {
        return None;
    }
    let descriptor = font.get(b"FontDescriptor").map(|d| doc.resolve(d)).and_then(|d| d.as_dict().cloned());
    if descriptor.as_ref().is_some_and(|d| d.get(b"FontFile").is_some() || d.get(b"FontFile2").is_some() || d.get(b"FontFile3").is_some()) {
        return None;
    }
    // The symbolic standard fonts have letters of their own; no face here draws them.
    let base = font.name(b"BaseFont").map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
    let std = Std14::from_base_font(&base);
    if matches!(std, Some(Std14::Symbol | Std14::ZapfDingbats))
        || descriptor.as_ref().and_then(|d| d.get(b"Flags")).and_then(Object::as_int).is_some_and(|f| f & 4 != 0 && f & 32 == 0 && std.is_none())
    {
        return None;
    }
    // A font with no encoding, or one with only differences, takes its codes from the standard
    // Latin set; it is given a WinAnsi base with differences for the codes that differ, so it
    // draws the same letters in a TrueType font (6.2.11.6).
    let rebased = !latin_encoding(doc, font);
    if rebased && !standard_based(doc, font) {
        return None;
    }
    let flags = descriptor.as_ref().and_then(|d| d.get(b"Flags")).and_then(Object::as_int).unwrap_or(0);
    let lower = base.to_ascii_lowercase();
    let bold = lower.contains("bold")
        || lower.contains("black")
        || flags & (1 << 18) != 0
        || matches!(
            std,
            Some(
                Std14::HelveticaBold
                    | Std14::HelveticaBoldOblique
                    | Std14::TimesBold
                    | Std14::TimesBoldItalic
                    | Std14::CourierBold
                    | Std14::CourierBoldOblique
            )
        );
    let italic = lower.contains("italic")
        || lower.contains("oblique")
        || flags & 64 != 0
        || matches!(
            std,
            Some(
                Std14::HelveticaOblique
                    | Std14::HelveticaBoldOblique
                    | Std14::TimesItalic
                    | Std14::TimesBoldItalic
                    | Std14::CourierOblique
                    | Std14::CourierBoldOblique
            )
        );
    let serif = flags & 2 != 0
        || matches!(std, Some(Std14::TimesRoman | Std14::TimesBold | Std14::TimesItalic | Std14::TimesBoldItalic))
        || lower.contains("times")
        || lower.contains("serif") && !lower.contains("sans");
    let mono = flags & 1 != 0
        || matches!(std, Some(Std14::Courier | Std14::CourierBold | Std14::CourierOblique | Std14::CourierBoldOblique))
        || lower.contains("courier")
        || lower.contains("mono");
    let face = choose(serif && !mono, mono, bold, italic)?;
    let metrics = Metrics::from_dict(doc, font);
    let encoding = rebased.then(|| win_ansi_with_differences(&metrics));
    let sfnt = FontRef::new(face.bytes).ok()?;
    let units = f64::from(sfnt.head().ok()?.units_per_em());
    let advances = sfnt.glyph_metrics(Size::unscaled(), LocationRef::default());
    let charmap = sfnt.charmap();
    let first = font.get(b"FirstChar").map(|v| doc.resolve(v)).and_then(|v| v.as_int()).and_then(|v| u8::try_from(v).ok()).unwrap_or(32);
    let last = font.get(b"LastChar").map(|v| doc.resolve(v)).and_then(|v| v.as_int()).and_then(|v| u8::try_from(v).ok()).unwrap_or(255);
    if last < first {
        return None;
    }
    let mut widths = Vec::new();
    for code in first..=last {
        let drawn = metrics.text_of(u32::from(code)).and_then(|t| t.chars().next()).and_then(|c| charmap.map(c)).filter(|g| g.to_u32() != 0);
        let width = match drawn {
            Some(g) => (f64::from(advances.advance_width(g).unwrap_or(0.0)) * 1000.0 / units * 1000.0).round() / 1000.0,
            // A code with no letter in this face keeps the width the document gave it.
            None => metrics.width(u32::from(code)) * 1000.0,
        };
        widths.push(if width.fract() == 0.0 { Object::Int(width as i64) } else { Object::Real(width) });
    }
    let key = (face.bytes.as_ptr() as usize, face.bytes.len());
    let program = match programs.get(&key) {
        Some(p) => p.clone(),
        None => {
            let p = craft_pdf::fonts::wire::font_program_stream(doc, face.bytes, false);
            programs.insert(key, p.clone());
            p
        }
    };
    let name: String = format!("{}-{}", face.family, face.style).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let m = sfnt.metrics(Size::unscaled(), LocationRef::default());
    let scale = 1000.0 / units;
    let bounds = m.bounds?;
    let mut d = craft_pdf::fonts::wire::build_font_descriptor(&craft_pdf::fonts::wire::FontDescriptorSpec {
        font_name: &name,
        family: face.family,
        italic_angle: f64::from(m.italic_angle),
        ascent: f64::from(m.ascent) * scale,
        descent: f64::from(m.descent) * scale,
        cap_height: f64::from(m.cap_height.unwrap_or(m.ascent)) * scale,
        bbox: [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max].map(|v| f64::from(v) * scale),
        cff: false,
        program,
    });
    // Non-symbolic: the font's /Encoding, not the program's own cmap, picks the glyphs.
    d.set(b"Flags".to_vec(), Object::Int(32 | if italic { 64 } else { 0 } | if serif { 2 } else { 0 } | if mono { 1 } else { 0 }));
    let descriptor_ref = doc.add(Object::Dict(d));
    doc.update_dict(at, |f| {
        f.set(b"Subtype".to_vec(), Object::name("TrueType"));
        f.set(b"BaseFont".to_vec(), Object::name(&name));
        if let Some(e) = encoding {
            f.set(b"Encoding".to_vec(), e);
        }
        f.set(b"FirstChar".to_vec(), Object::Int(i64::from(first)));
        f.set(b"LastChar".to_vec(), Object::Int(i64::from(last)));
        f.set(b"Widths".to_vec(), Object::Array(widths));
        f.set(b"FontDescriptor".to_vec(), Object::Ref(descriptor_ref));
    })
    .ok()?;
    Some(Embedded { name: base, family: face.family.to_owned(), same_metrics: face.same_metrics })
}

/// Whether the font's codes mean the same in a TrueType font: a WinAnsi or MacRoman encoding, with
/// or without differences (6.2.11.6 asks no more of a non-symbolic font).
fn latin_encoding(doc: &Document, font: &Dict) -> bool {
    let Some(encoding) = font.get(b"Encoding").map(|e| doc.resolve(e)) else { return false };
    match &*encoding {
        Object::Name(n) => matches!(n.as_slice(), b"WinAnsiEncoding" | b"MacRomanEncoding"),
        Object::Dict(d) => matches!(d.name(b"BaseEncoding"), Some(b"WinAnsiEncoding" | b"MacRomanEncoding")),
        _ => false,
    }
}

/// Whether the font's codes come from the standard Latin set: no `/Encoding`, or a dictionary
/// with differences and no base (or the standard one).
fn standard_based(doc: &Document, font: &Dict) -> bool {
    match font.get(b"Encoding").map(|e| doc.resolve(e)).as_deref() {
        None => true,
        Some(Object::Name(n)) => n.as_slice() == b"StandardEncoding",
        Some(Object::Dict(d)) => d.name(b"BaseEncoding").is_none_or(|b| b == b"StandardEncoding"),
        _ => false,
    }
}

/// `/Encoding` for the stand-in: WinAnsi, with differences for the codes whose letter (as the
/// document's own encoding reads it) is not WinAnsi's.
fn win_ansi_with_differences(metrics: &Metrics) -> Object {
    use craft_pdf::fonts::encodings::{NAMES, WIN_ANSI};
    let mut differences = Vec::new();
    let mut last: Option<u32> = None;
    for code in 32u32..=255 {
        let Some(want) = metrics.text_of(code).and_then(|t| t.chars().next()) else { continue };
        if WIN_ANSI.get(code as usize) == Some(&u32::from(want)) {
            continue;
        }
        let Some((glyph, _)) = NAMES.iter().find(|(_, u)| *u == u32::from(want)) else { continue };
        if last != Some(code.wrapping_sub(1)) {
            differences.push(Object::Int(i64::from(code)));
        }
        differences.push(Object::name(glyph));
        last = Some(code);
    }
    let mut d = Dict::new();
    d.set(b"Type".to_vec(), Object::name("Encoding"));
    d.set(b"BaseEncoding".to_vec(), Object::name("WinAnsiEncoding"));
    if !differences.is_empty() {
        d.set(b"Differences".to_vec(), Object::Array(differences));
    }
    Object::Dict(d)
}

fn choose(serif: bool, mono: bool, bold: bool, italic: bool) -> Option<Chosen> {
    let family = if mono {
        "Liberation Mono"
    } else if serif {
        "Liberation Serif"
    } else {
        "Liberation Sans"
    };
    let style = match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    };
    if let Some(f) = CRAFT_FONTS.iter().find(|f| f.family == family && f.style == style) {
        return Some(Chosen { bytes: f.bytes, family: f.family, style: f.style, same_metrics: true });
    }
    // Inter is always built in; it has no italic, and its bold is SemiBold.
    let f = document_latin_fonts(bold).into_iter().next()?;
    Some(Chosen { bytes: f.bytes, family: f.family, style: f.style, same_metrics: false })
}
