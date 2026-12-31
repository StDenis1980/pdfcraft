//! Where each object of a group moves to line up or spread out, in top-left-origin points.

/// The `(dx, dy)` each of `boxes` (`[x0, y0, x1, y1]`) moves by for `action`: `left`, `right`, `top`, `bottom`
/// (to that edge of the outermost box), `center` and `middle` (to the middle of the group's box) or
/// `distribute_horizontal` and `distribute_vertical` (equal gaps; the two outermost stay put). `None` for any
/// other action, or for a group too short for it (distributing needs three boxes).
pub fn shifts(boxes: &[[f64; 4]], action: &str) -> Option<Vec<(f64, f64)>> {
    // Spreading needs a first, a last and something between; a shorter group has nothing to spread.
    if boxes.is_empty() || (action.starts_with("distribute") && boxes.len() < 3) {
        return None;
    }
    let min = |k: usize| boxes.iter().map(|b| b[k]).fold(f64::INFINITY, f64::min);
    let max = |k: usize| boxes.iter().map(|b| b[k]).fold(f64::NEG_INFINITY, f64::max);
    let mut out = vec![(0.0, 0.0); boxes.len()];
    match action {
        "left" => boxes.iter().zip(&mut out).for_each(|(b, o)| o.0 = min(0) - b[0]),
        "right" => boxes.iter().zip(&mut out).for_each(|(b, o)| o.0 = max(2) - b[2]),
        "top" => boxes.iter().zip(&mut out).for_each(|(b, o)| o.1 = min(1) - b[1]),
        "bottom" => boxes.iter().zip(&mut out).for_each(|(b, o)| o.1 = max(3) - b[3]),
        "center" => {
            let mid = (min(0) + max(2)) / 2.0;
            boxes.iter().zip(&mut out).for_each(|(b, o)| o.0 = mid - (b[0] + b[2]) / 2.0);
        }
        "middle" => {
            let mid = (min(1) + max(3)) / 2.0;
            boxes.iter().zip(&mut out).for_each(|(b, o)| o.1 = mid - (b[1] + b[3]) / 2.0);
        }
        "distribute_horizontal" | "distribute_vertical" => {
            let k = usize::from(action == "distribute_vertical");
            let mut order: Vec<usize> = (0..boxes.len()).collect();
            order.sort_by(|&a, &b| boxes[a][k].total_cmp(&boxes[b][k]));
            let size = |i: usize| boxes[i][k + 2] - boxes[i][k];
            let (first, last) = (order[0], order[order.len() - 1]);
            let span = boxes[last][k + 2].max(max(k + 2)) - boxes[first][k];
            let gap = (span - order.iter().map(|&i| size(i)).sum::<f64>()) / (order.len() - 1) as f64;
            let mut at = boxes[first][k];
            for &i in &order {
                let d = at - boxes[i][k];
                if k == 0 {
                    out[i].0 = d
                } else {
                    out[i].1 = d
                }
                at += size(i) + gap;
            }
        }
        _ => return None,
    }
    Some(out)
}

impl crate::Document {
    /// The edit that lines up or spreads the `targets` of `page` (see [`shifts`] for the actions), one undo step:
    /// each object is moved by the offset that takes it to its place, in the page's displayed directions.
    pub fn align_objects(&self, page: usize, targets: &[crate::ObjectTarget], action: &str) -> Result<(crate::Edit, Vec<[f64; 2]>), String> {
        if targets.len() < 2 || (action.starts_with("distribute") && targets.len() < 3) {
            return Err(if action.starts_with("distribute") {
                "select 3 or more objects to spread out"
            } else {
                "select 2 or more objects to line up"
            }
            .into());
        }
        let info = self.info.pages.get(page).ok_or("the page no longer exists")?;
        let inventory = self.editable_objects(page)?;
        let mut boxes = Vec::new();
        for target in targets {
            let object = inventory.iter().find(|o| o.target == *target).ok_or("a selected object no longer exists; select the objects again")?;
            let r = object.rect;
            let (u, v) = (info.user_to_view(r[0] as f32, r[1] as f32), info.user_to_view(r[2] as f32, r[3] as f32));
            boxes.push([u[0].min(v[0]), u[1].min(v[1]), u[0].max(v[0]), u[1].max(v[1])].map(f64::from));
        }
        let shifts = shifts(&boxes, action).ok_or_else(|| format!("unknown alignment {action:?}"))?;
        // Objects that move by the same amount move together.
        let mut groups: Vec<([f64; 2], Vec<crate::ObjectTarget>)> = Vec::new();
        let mut offsets = Vec::new();
        for (target, (dx, dy)) in targets.iter().zip(shifts) {
            if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
                offsets.push([0.0, 0.0]);
                continue;
            }
            let offset = self.object_move_offset(page, [dx, dy])?;
            offsets.push(offset);
            match groups.iter_mut().find(|g| (g.0[0] - offset[0]).abs() < 1e-6 && (g.0[1] - offset[1]).abs() < 1e-6) {
                Some(group) => group.1.push(*target),
                None => groups.push((offset, vec![*target])),
            }
        }
        if groups.is_empty() {
            return Err("the objects are already in place".into());
        }
        let edits = groups.into_iter().map(|(offset, objects)| crate::Edit::MoveObjects { page, objects, offset }).collect();
        Ok((crate::Edit::Batch { label: "Align objects".into(), edits }, offsets))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligning_moves_every_box_to_the_same_line_and_spreading_leaves_equal_gaps() {
        let boxes = [[10.0, 0.0, 30.0, 10.0], [50.0, 20.0, 60.0, 50.0], [100.0, 5.0, 150.0, 15.0]];
        let moved = |action: &str| -> Vec<[f64; 4]> {
            let s = shifts(&boxes, action).unwrap();
            boxes.iter().zip(s).map(|(b, (dx, dy))| [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy]).collect()
        };
        assert!(moved("left").iter().all(|b| b[0] == moved("left")[0][0]));
        assert!(moved("bottom").iter().all(|b| b[3] == 50.0));
        let centred = moved("center");
        assert!(centred.iter().all(|b| (b[0] + b[2]) / 2.0 == (centred[0][0] + centred[0][2]) / 2.0));
        let spread = moved("distribute_horizontal");
        assert_eq!(spread[0][0], boxes[0][0], "the outermost stay put");
        assert_eq!(spread[2][2], boxes[2][2]);
        assert!(((spread[1][0] - spread[0][2]) - (spread[2][0] - spread[1][2])).abs() < 1e-9, "equal gaps");
        assert!(shifts(&boxes, "sideways").is_none());
        assert!(shifts(&boxes[..2], "distribute_horizontal").is_none() && shifts(&[], "left").is_none(), "too few boxes");
    }
}
