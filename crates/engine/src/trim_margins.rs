//! Remove white margins: crop each page to the area that has marks on it.

use pdfcraft_render::{PageRenderer, RenderRequest};

use crate::{BoxSpec, DocId, Edit, EditError, PageBox, Session};

/// Pixels per point a page is measured at: enough to find a margin to within a point or two.
const SCALE: f32 = 1.0;

/// How far past the marks the new crop box reaches, in points, so letters are not cut at the edge.
const PAD: f64 = 3.0;

/// The longest side, in pixels, a page is drawn at to be measured.
const MAX_SIDE: f64 = 2000.0;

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

/// What Remove white margins found: the edit to apply (when any page needs it), and the pages it could not read.
#[derive(Debug)]
pub struct TrimPlan {
    pub edit: Option<Edit>,
    /// How many pages the edit crops.
    pub trimmed: usize,
    /// Pages that could not be drawn to be measured, so were left as they are.
    pub unreadable: Vec<usize>,
}

impl Session {
    /// Crop each of `pages` to its marks (with a small pad), as one undo step. Returns the plan's counts after
    /// applying it; a blank page, or one already trimmed, is left alone.
    pub fn trim_white_margins(&mut self, id: DocId, pages: &[usize]) -> Result<TrimPlan, EditError> {
        let mut plan = self.trim_white_margins_plan(id, pages)?;
        if let Some(edit) = plan.edit.take() {
            self.apply(id, edit)?;
        }
        Ok(plan)
    }

    /// What [`Self::trim_white_margins`] would do, without doing it.
    pub fn trim_white_margins_plan(&self, id: DocId, pages: &[usize]) -> Result<TrimPlan, EditError> {
        let doc = self.get(id).ok_or_else(|| EditError::Invalid("no such document".into()))?;
        let mut renderer = PageRenderer::new(doc.bytes.clone(), doc.config.clone());
        let mut edits = Vec::new();
        let mut unreadable = Vec::new();
        for &page in pages {
            let Some(info) = doc.info.pages.get(page) else { continue };
            let (w, h) = (f64::from(info.width), f64::from(info.height));
            // A very large page (a poster, a map) is drawn smaller, so measuring it stays cheap.
            let scale = (MAX_SIDE / w.max(h).max(1.0)).min(f64::from(SCALE)) as f32;
            let rendered = renderer.render(RenderRequest { page, scale, ..Default::default() });
            if rendered.error.is_some() {
                unreadable.push(page);
                continue;
            }
            let Some([u0, v0, u1, v1]) = ink_bounds(rendered.width as usize, rendered.height as usize, &rendered.rgba) else { continue };
            // One drawn pixel more, as a shrunk page is measured coarsely.
            let pad = PAD + 1.0 / f64::from(scale);
            let (x0, y0) = ((u0 * w - pad).max(0.0), (v0 * h - pad).max(0.0));
            let (x1, y1) = ((u1 * w + pad).min(w), (v1 * h + pad).min(h));
            if x0 < 0.5 && y0 < 0.5 && x1 > w - 0.5 && y1 > h - 0.5 {
                continue;
            }
            // View space (after /Rotate, y down) to user space: the box is the corners' bounding rectangle.
            let a = info.view_to_user_f64(x0, y0);
            let b = info.view_to_user_f64(x1, y1);
            let rect = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
            edits.push(Edit::SetPageBox { pages: vec![page], which: PageBox::Crop, spec: BoxSpec::Rect(rect) });
        }
        let trimmed = edits.len();
        let edit = (trimmed > 0).then(|| Edit::Batch { label: "Remove white margins".into(), edits });
        Ok(TrimPlan { edit, trimmed, unreadable })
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
