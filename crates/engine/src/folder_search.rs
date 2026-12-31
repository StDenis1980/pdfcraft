//! Searching the text of PDF files that are not open: one file's bytes at a time, page by page.
//! The caller finds the files and holds them to its folders; this reads and searches one.

use std::sync::Arc;

use pdfcraft_render::{PageRenderer, RenderConfig, RenderRequest, RequestKind};

/// Most pages of one file that are read.
pub const MAX_PAGES: usize = 5_000;

/// One place a phrase was found in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The 1-based page.
    pub page: usize,
    /// The text that matched, as the page spells it.
    pub text: String,
    /// The line of text the match sits on (cut if it is very long).
    pub line: String,
}

/// Longest line kept in a [`Found`], in bytes.
const MAX_LINE_BYTES: usize = 400;

/// The first `per_file` places `query` is found in the PDF `bytes` (case- and accent-insensitive),
/// in page order. Stops early, with what was found so far, when `keep_going` returns `false`.
/// Fails when no page can be read, for example for a damaged file or one that needs a password.
pub fn search_bytes(bytes: Arc<Vec<u8>>, query: &str, per_file: usize, keep_going: &dyn Fn() -> bool) -> Result<Vec<Found>, String> {
    let mut renderer = PageRenderer::new(bytes, RenderConfig::default());
    let pages = renderer.page_count();
    if pages == 0 {
        return Err("no pages could be read (a password may be needed)".to_owned());
    }
    let mut found = Vec::new();
    for page in 0..pages.min(MAX_PAGES) {
        if found.len() >= per_file || !keep_going() {
            break;
        }
        let out = renderer.render(RenderRequest { page, kind: RequestKind::Text, tile: None, scale: 1.0, tag: 0, preview: false });
        let Some(text) = out.text else { continue };
        for range in text.find_opts_limited(query, false, false, per_file - found.len()) {
            let line = text.line_at(range.start).map_or(range.clone(), |(a, b)| a..b);
            let mut line = text.text_of(line);
            line.truncate(line.floor_char_boundary(MAX_LINE_BYTES.min(line.len())));
            found.push(Found { page: page + 1, text: text.text_of(range), line });
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;

    #[test]
    fn finds_by_ignoring_accents_and_stops_at_the_limit() {
        let pdf = Session::new().create_from_text("Doc", "Calle Alcalá 12\u{c}Otra alcalá y ALCALÁ").unwrap();
        let all = search_bytes(pdf.clone(), "alcala", 10, &|| true).unwrap();
        assert_eq!(all.iter().map(|f| f.page).collect::<Vec<_>>(), [1, 2, 2]);
        assert!(all[0].line.contains("Calle"));
        assert_eq!(search_bytes(pdf.clone(), "alcala", 2, &|| true).unwrap().len(), 2);
        assert!(search_bytes(pdf, "alcala", 10, &|| false).unwrap().is_empty(), "cancelled at once");
        assert!(search_bytes(Arc::new(b"not a pdf".to_vec()), "x", 1, &|| true).is_err());
    }
}
