//! Remove white margins: crop each page to the area that has marks on it.

use pdfcraft_render::{PageRenderer, RenderRequest};

use crate::{BoxSpec, DocId, Edit, EditError, PageBox, Session};

/// Pixels per point a page is measured at: enough to find a margin to within a point or two.
const SCALE: f32 = 1.0;

/// How far past the marks the new crop box reaches, in points, so letters are not cut at the edge.
const PAD: f64 = 3.0;

/// The normalised bounds `[u0, v0, u1, v1]` of the pixels that are not (near) white or transparent.
fn ink_bounds(w: usize, h: usize, rgba: &[u8]) -> Option<[f64; 4]> {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (y, row) in rgba.chunks_exact(w * 4).take(h).enumerate() {
        for (x, p) in row.as_chunks::<4>().0.iter().enumerate() {
            // Premultiplied, so white stays 255 only where it is opaque.
            if p[3] > 16 && (p[0] < 240 || p[1] < 240 || p[2] < 240) {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > x0 && y1 > y0).then_some([x0 as f64 / w as f64, y0 as f64 / h as f64, x1 as f64 / w as f64, y1 as f64 / h as f64])
}

impl Session {
    /// Crop each of `pages` to its marks (with a small pad), as one undo step. Returns how many pages were
    /// cropped; a blank page, or one already trimmed, is left alone.
    pub fn trim_white_margins(&mut self, id: DocId, pages: &[usize]) -> Result<usize, EditError> {
        let Some((edit, count)) = self.trim_white_margins_edit(id, pages)? else { return Ok(0) };
        self.apply(id, edit)?;
        Ok(count)
    }

    /// The edit [`Self::trim_white_margins`] applies and how many pages it crops, or `None` when no page needs it.
    pub fn trim_white_margins_edit(&self, id: DocId, pages: &[usize]) -> Result<Option<(Edit, usize)>, EditError> {
        let doc = self.get(id).ok_or_else(|| EditError::Invalid("no such document".into()))?;
        let mut renderer = PageRenderer::new(doc.bytes.clone(), doc.config.clone());
        let mut edits = Vec::new();
        for &page in pages {
            let Some(info) = doc.info.pages.get(page) else { continue };
            let rendered = renderer.render(RenderRequest { page, scale: SCALE, ..Default::default() });
            if rendered.error.is_some() {
                continue;
            }
            let Some([u0, v0, u1, v1]) = ink_bounds(rendered.width as usize, rendered.height as usize, &rendered.rgba) else { continue };
            let (w, h) = (f64::from(info.width), f64::from(info.height));
            let (x0, y0) = ((u0 * w - PAD).max(0.0), (v0 * h - PAD).max(0.0));
            let (x1, y1) = ((u1 * w + PAD).min(w), (v1 * h + PAD).min(h));
            if x0 < 0.5 && y0 < 0.5 && x1 > w - 0.5 && y1 > h - 0.5 {
                continue;
            }
            // View space (after /Rotate, y down) to user space: the box is the corners' bounding rectangle.
            let a = info.view_to_user_f64(x0, y0);
            let b = info.view_to_user_f64(x1, y1);
            let rect = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
            edits.push(Edit::SetPageBox { pages: vec![page], which: PageBox::Crop, spec: BoxSpec::Rect(rect) });
        }
        let count = edits.len();
        Ok((count > 0).then(|| (Edit::Batch { label: "Remove white margins".into(), edits }, count)))
    }
}

#[cfg(test)]
mod tests {
    use super::ink_bounds;

    #[test]
    fn marks_bound_the_area_and_a_blank_page_has_none() {
        let (w, h) = (10, 20);
        let mut px = vec![255u8; w * h * 4];
        assert_eq!(ink_bounds(w, h, &px), None);
        for (x, y) in [(2, 5), (6, 12)] {
            let i = (y * w + x) * 4;
            px[i..i + 3].copy_from_slice(&[0, 0, 0]);
        }
        let [u0, v0, u1, v1] = ink_bounds(w, h, &px).unwrap();
        assert!(u0 < u1 && v0 < v1 && u0 > 0.0 && u1 < 1.0 && v0 > 0.0 && v1 < 1.0);
    }
}
