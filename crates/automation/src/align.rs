//! Where each box of a group moves to line up or spread out, in top-left-origin points.

/// The `(dx, dy)` each of `boxes` (`[x0, y0, x1, y1]`) moves by for `action`: `left`, `right`, `top`, `bottom`
/// (to that edge of the outermost box), `center` and `middle` (to the middle of the group's box) or
/// `distribute_horizontal` and `distribute_vertical` (equal gaps; the two outermost stay put). `None` for any
/// other action.
pub(crate) fn shifts(boxes: &[[f64; 4]], action: &str) -> Option<Vec<(f64, f64)>> {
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
    }
}
