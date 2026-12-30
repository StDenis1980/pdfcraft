use egui::{Color32, CornerRadius, Stroke};

/// Show art, trim and bleed boxes: the colours of Acrobat's Set Page Boxes ▸ Show All Boxes
/// (art red, trim green, bleed blue), drawn bleed, trim, art (outermost first).
const SHOWN: [(usize, Color32); 3] =
    [(0, Color32::from_rgb(0x00, 0x50, 0xF0)), (1, Color32::from_rgb(0x00, 0xA0, 0x00)), (2, Color32::from_rgb(0xE0, 0x00, 0x00))];

/// The bleed, trim and art boxes each page sets, read once per document generation: walking
/// the page tree every frame would cost a long document its frame rate.
#[derive(Default)]
pub(crate) struct ShownBoxes {
    read_at: Option<u64>,
    boxes: std::sync::Arc<Vec<[Option<[f64; 4]>; 3]>>,
}

impl ShownBoxes {
    pub(crate) fn get(&mut self, doc: &pdfcraft_engine::Document) -> std::sync::Arc<Vec<[Option<[f64; 4]>; 3]>> {
        let generation = doc.edit_generation();
        if self.read_at != Some(generation) {
            self.boxes = std::sync::Arc::new(doc.defined_page_boxes());
            self.read_at = Some(generation);
        }
        self.boxes.clone()
    }
}

/// Outline `page`'s own boxes, clipped to the page as shown: a box past the crop box is cut at
/// the page's edge, as the rest of the page is.
pub(crate) fn paint_shown(
    painter: &egui::Painter,
    xf: &crate::canvas::PageXform,
    info: &pdfcraft_render::DocInfo,
    page: usize,
    boxes: &[[Option<[f64; 4]>; 3]],
) {
    let Some(own) = boxes.get(page) else { return };
    if page >= info.pages.len() {
        return;
    }
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(xf.rect));
    for (k, color) in SHOWN {
        let Some(Some(r)) = own.get(k) else { continue };
        let shown = xf.user_rect(info, page, [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]);
        painter.rect_stroke(shown, CornerRadius::ZERO, Stroke::new(1.0, color), egui::StrokeKind::Middle);
        // Repeated tick groups identify each type even when a box edge is partly clipped.
        for line in box_ticks(shown, painter.clip_rect(), k + 1) {
            painter.line_segment(line, Stroke::new(1.0, color));
        }
    }
}

/// Tick groups on each edge, generated only near the visible clip to bound work for huge boxes.
fn box_ticks(rect: egui::Rect, clip: egui::Rect, count: usize) -> Vec<[egui::Pos2; 2]> {
    const PERIOD: f32 = 30.0;
    const SPACING: f32 = 3.0;
    let mut out = Vec::new();
    let mut edge = |from: f32, to: f32, fixed: f32, other: f32, horizontal: bool| {
        let (along, across) = if horizontal { (clip.x_range(), clip.y_range()) } else { (clip.y_range(), clip.x_range()) };
        let end_tick = fixed + (other - fixed).abs().min(5.0) * (other - fixed).signum();
        if fixed.min(end_tick) > across.max || fixed.max(end_tick) < across.min {
            return;
        }
        let start = from.max(along.min - SPACING * (count - 1) as f32);
        let end = to.min(along.max);
        let mut at = start + (from - start).rem_euclid(PERIOD);
        while at <= end && out.len() + count <= 4096 {
            for i in 0..count {
                let p = at + i as f32 * SPACING;
                if p > end {
                    break;
                }
                if p >= along.min {
                    out.push(if horizontal {
                        [egui::pos2(p, fixed), egui::pos2(p, end_tick)]
                    } else {
                        [egui::pos2(fixed, p), egui::pos2(end_tick, p)]
                    });
                }
            }
            let next = at + PERIOD;
            if next <= at {
                break;
            }
            at = next;
        }
    };
    edge(rect.left(), rect.right(), rect.top(), rect.bottom(), true);
    edge(rect.left(), rect.right(), rect.bottom(), rect.top(), true);
    edge(rect.top(), rect.bottom(), rect.left(), rect.right(), false);
    edge(rect.top(), rect.bottom(), rect.right(), rect.left(), false);
    out
}

/// The distance in points between grid lines: an inch, or a centimetre where the units are metric.
pub(crate) fn grid_step(units: crate::units::Unit) -> f32 {
    match units {
        crate::units::Unit::Millimetres | crate::units::Unit::Centimetres => 72.0 / 2.54,
        crate::units::Unit::Inches | crate::units::Unit::Points => 72.0,
    }
}

/// The grid over `page`: a faint line every `step` points from the crop box's corner, as far as the page shows. Capped
/// so a tiny step on a huge page can't flood a frame.
pub(crate) fn paint_grid(painter: &egui::Painter, xf: &crate::canvas::PageXform, info: &pdfcraft_render::DocInfo, page: usize, step: f32) {
    let Some(p) = info.pages.get(page) else { return };
    let [x0, y0, x1, y1] = p.crop;
    if step < 1.0 || !(x1 > x0 && y1 > y0) {
        return;
    }
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(xf.rect));
    let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x00, 0x60, 0xC0, 90));
    let lines = |from: f32, to: f32| ((to - from) / step).floor() as usize;
    for k in 0..=lines(x0, x1).min(400) {
        let x = x0 + k as f32 * step;
        let r = xf.user_rect(info, page, [x, y0, x, y1]);
        painter.line_segment([r.min, r.max], stroke);
    }
    for k in 0..=lines(y0, y1).min(400) {
        let y = y0 + k as f32 * step;
        let r = xf.user_rect(info, page, [x0, y, x1, y]);
        painter.line_segment([r.min, r.max], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_box_kinds_have_distinct_inward_tick_counts() {
        let rect = egui::Rect::from_min_max(egui::pos2(10.0, 20.0), egui::pos2(90.0, 60.0));
        for (kind, _) in SHOWN {
            let ticks = box_ticks(rect, rect, kind + 1);
            assert!(ticks.len() >= 4 * (kind + 1));
            assert!(ticks.iter().flatten().all(|p| rect.contains(*p)));
        }
        // A clip that shows exactly one group on the top edge still distinguishes each box.
        let clip = egui::Rect::from_min_max(egui::pos2(40.0, 19.0), egui::pos2(48.0, 26.0));
        for count in 1..=3 {
            let ticks = box_ticks(rect, clip, count);
            assert_eq!(ticks.len(), count);
            for (i, tick) in ticks.into_iter().enumerate() {
                let x = 40.0 + i as f32 * 3.0;
                assert_eq!(tick, [egui::pos2(x, 20.0), egui::pos2(x, 25.0)]);
            }
        }
    }
}
