//! PDF/A-2 6.2.11.5: the widths a font dictionary gives for glyphs agree with the font program's.

use pdfcraft_cos::{Dict, Document, ObjRef, Object};
use skrifa::raw::TableProvider as _;
use skrifa::{
    FontRef, MetadataProvider as _,
    instance::{LocationRef, Size},
};
use std::collections::{HashMap, HashSet};

/// The largest font program read for its widths.
const MAX_FONT: usize = 32 * 1024 * 1024;
/// How far a width may differ from the program's, in thousandths of an em (rounding).
const TOLERANCE: f64 = 1.0;
// A glyph whose program width is 0 is one a subset emptied because the text never draws it, so it is not judged.

/// Whether an embedded TrueType font's `/Widths` (or a CID font's `/W`) disagree with its font program for a glyph
/// the font dictionary gives a width to. Only mappings that can be told without the glyph list are judged: the
/// printable ASCII codes of a non-symbolic simple font with a Roman encoding and no `/Differences` on them, and the
/// CIDs of a CIDFontType2 font with an Identity map. Anything else is not judged, so a `false` is not a promise.
pub(crate) fn widths_disagree(doc: &Document, font: &Dict, used: &HashSet<u32>) -> bool {
    match font.name(b"Subtype") {
        Some(b"TrueType") => simple_disagrees(doc, font, used),
        Some(b"Type0") => identity_encoded(doc, font) && descendant(doc, font).is_some_and(|d| cid_disagrees(doc, &d, used)),
        _ => false,
    }
}

fn descendant(doc: &Document, type0: &Dict) -> Option<Dict> {
    let list = type0.get(b"DescendantFonts").map(|x| doc.resolve(x))?;
    let first = list.as_array()?.first().cloned()?;
    doc.resolve(&first).as_dict().cloned()
}

fn program(doc: &Document, font: &Dict) -> Option<Vec<u8>> {
    let fd = doc.resolve(font.get(b"FontDescriptor")?);
    let file = doc.resolve(fd.as_dict()?.get(b"FontFile2")?);
    match &*file {
        Object::Stream(s) => s.decoded_within(MAX_FONT).ok().map(|b| b.to_vec()),
        _ => None,
    }
}

fn number(doc: &Document, o: &Object) -> Option<f64> {
    doc.resolve(o).as_f64()
}

/// The advance of `gid` in thousandths of an em.
fn advance(font: &FontRef, gid: skrifa::GlyphId) -> Option<f64> {
    let upem = f64::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em);
    let w = font.glyph_metrics(Size::unscaled(), LocationRef::default()).advance_width(gid)?;
    (upem > 0.0).then(|| f64::from(w) * 1000.0 / upem)
}

fn simple_disagrees(doc: &Document, font: &Dict, used: &HashSet<u32>) -> bool {
    let roman = |n: &[u8]| n == b"MacRomanEncoding" || n == b"WinAnsiEncoding";
    let (base_ok, differences) = match font.get(b"Encoding").map(|e| doc.resolve(e)).as_deref() {
        Some(Object::Name(n)) => (roman(n), Vec::new()),
        Some(Object::Dict(e)) => {
            let base = e.get(b"BaseEncoding").map(|b| doc.resolve(b));
            let ok = matches!(base.as_deref(), Some(Object::Name(n)) if roman(n));
            (ok, differing_codes(doc, e))
        }
        _ => (false, Vec::new()),
    };
    if !base_ok {
        return false;
    }
    let Some(widths) = font.get(b"Widths").map(|w| doc.resolve(w)).and_then(|w| w.as_array().cloned()) else { return false };
    let Some(first) = font.get(b"FirstChar").and_then(|f| number(doc, f)).map(|f| f as i64) else { return false };
    let Some(data) = program(doc, font) else { return false };
    let Ok(face) = FontRef::new(&data) else { return false };
    let charmap = face.charmap();
    for (i, w) in widths.iter().enumerate() {
        let code = first + i as i64;
        if !(32..=126).contains(&code) || differences.contains(&code) || !used.contains(&(code as u32)) {
            continue;
        }
        // A width of 0 is what subsetting leaves for a code the text never uses: veraPDF judges the glyphs drawn.
        let (Some(given), Some(ch)) = (number(doc, w).filter(|w| *w > 0.0), char::from_u32(code as u32)) else { continue };
        let Some(gid) = charmap.map(ch) else { continue };
        if gid.to_u32() == 0 {
            continue;
        }
        if advance(&face, gid).is_some_and(|real| real > 0.0 && (real - given).abs() > TOLERANCE) {
            return true;
        }
    }
    false
}

/// The character codes a `/Differences` array renames.
fn differing_codes(doc: &Document, encoding: &Dict) -> Vec<i64> {
    let mut codes = Vec::new();
    let Some(list) = encoding.get(b"Differences").map(|d| doc.resolve(d)).and_then(|d| d.as_array().cloned()) else { return codes };
    let mut at = 0i64;
    for item in list {
        match &*doc.resolve(&item) {
            Object::Name(_) => {
                codes.push(at);
                at += 1;
            }
            other => at = other.as_f64().map_or(at, |n| n as i64),
        }
    }
    codes
}

/// Whether a Type 0 font reads two bytes per code as the CID itself (Identity-H or -V).
fn identity_encoded(doc: &Document, type0: &Dict) -> bool {
    matches!(type0.get(b"Encoding").map(|e| doc.resolve(e)).as_deref(), Some(Object::Name(n)) if n == b"Identity-H" || n == b"Identity-V")
}

/// The `/W` array read once: each `(first, last, width)` in file order, so the first entry naming a CID wins.
/// Stops at the first malformed entry, as a reader that cannot continue would.
fn parse_w(doc: &Document, w: &[Object]) -> Vec<(i64, i64, f64)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < w.len() {
        let Some(first) = number(doc, &w[i]).map(|n| n as i64) else { break };
        match w.get(i + 1).map(|x| doc.resolve(x)).as_deref() {
            Some(Object::Array(list)) => {
                for (k, width) in list.iter().enumerate() {
                    let Some(width) = number(doc, width) else { break };
                    out.push((first + k as i64, first + k as i64, width));
                }
                i += 2;
            }
            Some(_) => {
                let (Some(last), Some(width)) = (w.get(i + 1).and_then(|x| number(doc, x)), w.get(i + 2).and_then(|x| number(doc, x))) else { break };
                out.push((first, last as i64, width));
                i += 3;
            }
            None => break,
        }
    }
    out
}

fn cid_disagrees(doc: &Document, cid_font: &Dict, used: &HashSet<u32>) -> bool {
    if cid_font.name(b"Subtype") != Some(b"CIDFontType2") {
        return false;
    }
    // Only an Identity map (or none, which means Identity).
    match cid_font.get(b"CIDToGIDMap").map(|m| doc.resolve(m)).as_deref() {
        None | Some(Object::Name(_)) => {}
        _ => return false,
    }
    let Some(w) = cid_font.get(b"W").map(|w| doc.resolve(w)).and_then(|w| w.as_array().cloned()) else { return false };
    let widths = parse_w(doc, &w);
    let default = cid_font.get(b"DW").and_then(|w| number(doc, w)).unwrap_or(1000.0);
    let Some(data) = program(doc, cid_font) else { return false };
    let Ok(face) = FontRef::new(&data) else { return false };
    let glyphs = face.maxp().map_or(0, |m| m.num_glyphs());
    used.iter().any(|&cid| {
        let Ok(gid) = u16::try_from(cid) else { return false };
        if gid == 0 || gid >= glyphs {
            return false;
        }
        let given = widths.iter().find(|r| (r.0..=r.1).contains(&i64::from(cid))).map_or(default, |r| r.2);
        advance(&face, skrifa::GlyphId::new(u32::from(gid))).is_some_and(|real| real > 0.0 && (real - given).abs() > TOLERANCE)
    })
}

/// The character codes (simple fonts) and CIDs (Type 0 fonts with an Identity encoding) the document's text is shown
/// with, by font object: the strings of `Tj`, `TJ`, `'` and `"` after a `Tf`, in each page's content and in each form
/// XObject, with the font names read from that scope's own `/Resources`.
pub(crate) fn used_codes(doc: &Document, objs: &[(ObjRef, std::sync::Arc<Object>)]) -> HashMap<ObjRef, HashSet<u32>> {
    let mut out: HashMap<ObjRef, HashSet<u32>> = HashMap::new();
    let mut budget = pdfcraft_cos::DecodeBudget::new(256 * 1024 * 1024, usize::MAX);
    let mut scan = |data: &[u8], resources: Option<&Dict>| {
        let Some(fonts) = resources.and_then(|r| r.get(b"Font")).map(|f| doc.resolve(f)).and_then(|f| f.as_dict().cloned()) else { return };
        let mut current: Option<ObjRef> = None;
        let mut wide = false;
        for op in pdfcraft_content::ops(data) {
            match op.op.as_slice() {
                b"Tf" => {
                    current = op.name(0).and_then(|n| fonts.get(n)).and_then(Object::as_ref);
                    wide = current.is_some_and(|r| doc.get(r).as_dict().is_some_and(|f| f.name(b"Subtype") == Some(b"Type0")));
                }
                b"Tj" | b"TJ" | b"'" | b"\"" => {
                    let Some(font) = current else { continue };
                    let set = out.entry(font).or_default();
                    for o in &op.operands {
                        let strings: Vec<&Object> = match o {
                            Object::Array(a) => a.iter().collect(),
                            other => vec![other],
                        };
                        for s in strings {
                            if let Object::String(bytes) = s {
                                if wide {
                                    set.extend(bytes.bytes.as_chunks::<2>().0.iter().map(|c| u32::from(c[0]) << 8 | u32::from(c[1])));
                                } else {
                                    set.extend(bytes.bytes.iter().map(|b| u32::from(*b)));
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    };
    for p in pdfcraft_model::pages(doc) {
        let resources = p.dict.get(b"Resources").map(|r| doc.resolve(r)).and_then(|r| r.as_dict().cloned());
        let list = match p.dict.get(b"Contents").map(|c| doc.resolve(c)).as_deref() {
            Some(Object::Array(a)) => a.clone(),
            Some(Object::Stream(_)) => p.dict.get(b"Contents").cloned().into_iter().collect(),
            _ => Vec::new(),
        };
        let mut data = Vec::new();
        for c in &list {
            if let Object::Stream(s) = &*doc.resolve(c)
                && let Ok(d) = budget.decode(s)
            {
                data.extend_from_slice(&d);
                data.push(b'\n');
            }
        }
        scan(&data, resources.as_ref());
    }
    for (_, o) in objs {
        if let Object::Stream(s) = &**o
            && s.dict.name(b"Subtype") == Some(b"Form")
            && let Ok(d) = budget.decode(s)
        {
            let resources = s.dict.get(b"Resources").map(|r| doc.resolve(r)).and_then(|r| r.as_dict().cloned());
            scan(&d, resources.as_ref());
        }
    }
    out
}

/// Whether [`widths_disagree`] can judge this font's widths: it has an embedded TrueType program it can read and
/// a mapping it understands.
fn judged(doc: &Document, font: &Dict) -> bool {
    match font.name(b"Subtype") {
        Some(b"TrueType") => {
            let roman = |n: &[u8]| n == b"MacRomanEncoding" || n == b"WinAnsiEncoding";
            let encoding_ok = match font.get(b"Encoding").map(|e| doc.resolve(e)).as_deref() {
                Some(Object::Name(n)) => roman(n),
                Some(Object::Dict(e)) => matches!(e.get(b"BaseEncoding").map(|b| doc.resolve(b)).as_deref(), Some(Object::Name(n)) if roman(n)),
                _ => false,
            };
            encoding_ok && font.get(b"Widths").is_some() && program(doc, font).is_some_and(|d| FontRef::new(&d).is_ok())
        }
        Some(b"Type0") => descendant(doc, font).is_some_and(|d| {
            identity_encoded(doc, font)
                && d.name(b"Subtype") == Some(b"CIDFontType2")
                && matches!(d.get(b"CIDToGIDMap").map(|m| doc.resolve(m)).as_deref(), None | Some(Object::Name(_)))
                && program(doc, &d).is_some_and(|p| FontRef::new(&p).is_ok())
        }),
        _ => false,
    }
}

/// The names of the fonts the text shows that [`widths_disagree`] could not judge: embedded, but not a TrueType font
/// it can map (Type 1, CFF, symbolic, or with an encoding it does not read).
pub(crate) fn not_compared(doc: &Document, objs: &[(ObjRef, std::sync::Arc<Object>)]) -> Vec<String> {
    let used = used_codes(doc, objs);
    let mut names: Vec<String> = used
        .iter()
        .filter(|(_, codes)| !codes.is_empty())
        .filter_map(|(r, _)| doc.get(*r).as_dict().cloned())
        .filter(|font| font.name(b"Subtype") != Some(b"Type3") && !judged(doc, font))
        .filter(|font| {
            let descriptor = if font.name(b"Subtype") == Some(b"Type0") {
                descendant(doc, font).and_then(|d| d.get(b"FontDescriptor").cloned())
            } else {
                font.get(b"FontDescriptor").cloned()
            };
            descriptor
                .map(|fd| doc.resolve(&fd))
                .and_then(|fd| fd.as_dict().cloned())
                .is_some_and(|fd| fd.get(b"FontFile").is_some() || fd.get(b"FontFile2").is_some() || fd.get(b"FontFile3").is_some())
        })
        .map(|font| font.name(b"BaseFont").map_or_else(|| "?".to_owned(), |n| String::from_utf8_lossy(n).into_owned()))
        .collect();
    names.sort();
    names.dedup();
    names
}
