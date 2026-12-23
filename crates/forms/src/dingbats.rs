//! Marks a widget draws with ZapfDingbats, redrawn as filled paths.
//!
//! PDF/A asks for every font a page draws with to be embedded (ISO 19005-2, 6.2.11.4), and no
//! program for ZapfDingbats is at hand. A check box or radio button appearance that shows its
//! mark as one ZapfDingbats character is therefore rewritten to draw the same mark as a path, so
//! the appearance no longer names the font. Only the marks of a check box, radio button or cross
//! are redrawn, from shapes of our own at the glyph's size and advance; a stream that shows any
//! other character in the font, or sets text state this does not follow, is left as it was.

use pdfcraft_content::{Op, parse, serialize_ops};
use pdfcraft_cos::{Dict, Document, ObjRef, Object, Stream};
use pdfcraft_fonts::Std14;

/// One piece of a glyph outline, in thousandths of an em.
#[derive(Clone, Copy)]
enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Curve(f64, f64, f64, f64, f64, f64),
    Close,
}

/// The shape of the ZapfDingbats character `code`, when it is one of the marks a form uses.
fn glyph(code: u8) -> Option<Vec<Seg>> {
    use Seg::{Close, Line, Move};
    let polygon = |points: &[(f64, f64)]| {
        let mut out = vec![Move(points[0].0, points[0].1)];
        out.extend(points[1..].iter().map(|&(x, y)| Line(x, y)));
        out.push(Close);
        out
    };
    match code {
        // a20, the heavy check mark.
        b'4' => Some(polygon(&[(60.0, 300.0), (190.0, 420.0), (330.0, 250.0), (690.0, 705.0), (811.0, 610.0), (330.0, 0.0)])),
        // The heavy ballot cross.
        b'8' => Some(polygon(&[
            (120.0, 0.0),
            (410.0, 290.0),
            (700.0, 0.0),
            (790.0, 90.0),
            (500.0, 380.0),
            (790.0, 670.0),
            (700.0, 760.0),
            (410.0, 470.0),
            (120.0, 760.0),
            (30.0, 670.0),
            (320.0, 380.0),
            (30.0, 90.0),
        ])),
        // a71, the black circle (a radio button's dot).
        b'l' => {
            let (cx, cy, r) = (396.0, 347.0, 361.0);
            let k = 0.552_284_75 * r;
            Some(vec![
                Move(cx + r, cy),
                Seg::Curve(cx + r, cy + k, cx + k, cy + r, cx, cy + r),
                Seg::Curve(cx - k, cy + r, cx - r, cy + k, cx - r, cy),
                Seg::Curve(cx - r, cy - k, cx - k, cy - r, cx, cy - r),
                Seg::Curve(cx + k, cy - r, cx + r, cy - k, cx + r, cy),
                Close,
            ])
        }
        // a73, the black square.
        b'n' => Some(polygon(&[(35.0, 0.0), (726.0, 0.0), (726.0, 691.0), (35.0, 691.0)])),
        _ => None,
    }
}

fn is_dingbats(doc: &Document, font: &Object) -> bool {
    doc.resolve(font).as_dict().and_then(|d| d.name(b"BaseFont")).is_some_and(|n| n == b"ZapfDingbats")
}

/// The name each ZapfDingbats font goes by in the stream's resources.
fn dingbat_names(doc: &Document, resources: &Dict) -> Vec<Vec<u8>> {
    let Some(fonts) = resources.get(b"Font").map(|f| doc.resolve(f)).and_then(|f| f.as_dict().cloned()) else { return Vec::new() };
    fonts.iter().filter(|(_, font)| is_dingbats(doc, font)).map(|(name, _)| name.clone()).collect()
}

type Matrix = [f64; 6];

/// The stream's operators with every ZapfDingbats mark as a path, or `None` when anything in it
/// is shown in that font that this cannot draw, or text state it does not follow is set.
fn redrawn(ops: &[Op], names: &[Vec<u8>]) -> Option<Vec<Op>> {
    let mut out: Vec<Op> = Vec::new();
    let mut pending: Vec<Op> = Vec::new();
    let (mut tm, mut line): (Matrix, Matrix) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let mut current: Option<f64> = None;
    for op in ops {
        let name = op.op.as_slice();
        match name {
            b"BT" => {
                tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                line = tm;
                out.push(op.clone());
            }
            b"ET" => {
                out.push(op.clone());
                if !pending.is_empty() {
                    out.push(Op::new("q", Vec::new()));
                    out.append(&mut pending);
                    out.push(Op::new("Q", Vec::new()));
                }
            }
            b"Tf" => {
                let on = op.name_back(1).is_some_and(|n| names.iter().any(|m| m == n));
                current = on.then(|| op.num_back(0).unwrap_or(0.0));
                if !on {
                    out.push(op.clone());
                }
            }
            // Spacing, scaling, rise and rendering mode change where a mark goes or how it fills.
            b"Tc" | b"Tw" | b"Ts" | b"Tr" if op.num_back(0).is_none_or(|v| v != 0.0) => return None,
            b"Tz" if op.num_back(0).is_none_or(|v| v != 100.0) => return None,
            b"Td" | b"TD" => {
                let [tx, ty] = op.nums::<2>()?;
                line = [line[0], line[1], line[2], line[3], line[4] + tx * line[0] + ty * line[2], line[5] + tx * line[1] + ty * line[3]];
                tm = line;
                out.push(op.clone());
            }
            b"Tm" => {
                tm = op.nums::<6>()?;
                line = tm;
                out.push(op.clone());
            }
            b"T*" | b"'" | b"\"" if current.is_some() => return None,
            b"Tj" | b"TJ" if current.is_some() => {
                let size = current.filter(|s| *s > 0.0)?;
                let mut shown: Vec<(u8, f64)> = Vec::new();
                match op.operands.last()? {
                    Object::String(s) => shown.extend(s.bytes.iter().map(|&c| (c, 0.0))),
                    Object::Array(items) => {
                        for item in items {
                            match item {
                                Object::String(s) => shown.extend(s.bytes.iter().map(|&c| (c, 0.0))),
                                other => shown.push((0, other.as_f64()?)),
                            }
                        }
                    }
                    _ => return None,
                }
                for (code, adjust) in shown {
                    if code == 0 {
                        // A TJ number moves the origin back by that many thousandths of the size.
                        let shift = -adjust / 1000.0 * size;
                        tm[4] += shift * tm[0];
                        tm[5] += shift * tm[1];
                        continue;
                    }
                    let shape = glyph(code)?;
                    pending.extend(path(&shape, &tm, size));
                    let advance = Std14::ZapfDingbats.width(code) / 1000.0 * size;
                    tm[4] += advance * tm[0];
                    tm[5] += advance * tm[1];
                }
            }
            _ => out.push(op.clone()),
        }
    }
    pending.is_empty().then_some(out)
}

/// A glyph's outline, placed by the text matrix at `size`, filled with the current colour.
fn path(shape: &[Seg], tm: &Matrix, size: f64) -> Vec<Op> {
    let place = |x: f64, y: f64| {
        let (x, y) = (x / 1000.0 * size, y / 1000.0 * size);
        (tm[0] * x + tm[2] * y + tm[4], tm[1] * x + tm[3] * y + tm[5])
    };
    let num = |v: f64| Object::Real((v * 1000.0).round() / 1000.0);
    let mut ops = Vec::new();
    for seg in shape {
        ops.push(match *seg {
            Seg::Move(x, y) => {
                let (x, y) = place(x, y);
                Op::new("m", vec![num(x), num(y)])
            }
            Seg::Line(x, y) => {
                let (x, y) = place(x, y);
                Op::new("l", vec![num(x), num(y)])
            }
            Seg::Curve(x1, y1, x2, y2, x3, y3) => {
                let ((x1, y1), (x2, y2), (x3, y3)) = (place(x1, y1), place(x2, y2), place(x3, y3));
                Op::new("c", vec![num(x1), num(y1), num(x2), num(y2), num(x3), num(y3)])
            }
            Seg::Close => Op::new("h", Vec::new()),
        });
    }
    ops.push(Op::new("f", Vec::new()));
    ops
}

/// The appearance streams of the widgets of `doc`: the normal appearance, or each of its states.
fn widget_appearances(doc: &Document) -> Vec<ObjRef> {
    let mut found = Vec::new();
    for number in doc.object_numbers() {
        let at = ObjRef::new(number, doc.generation(number));
        let object = doc.get(at);
        let Some(annot) = object.as_dict() else { continue };
        if annot.name(b"Subtype") != Some(b"Widget") {
            continue;
        }
        let Some(normal) = annot.get(b"AP").map(|ap| doc.resolve(ap)).and_then(|ap| ap.as_dict().and_then(|ap| ap.get(b"N").cloned())) else {
            continue;
        };
        match normal {
            Object::Ref(r) if matches!(&*doc.get(r), Object::Stream(_)) => found.push(r),
            other => {
                if let Some(states) = doc.resolve(&other).as_dict() {
                    found.extend(states.iter().filter_map(|(_, v)| if let Object::Ref(r) = v { Some(*r) } else { None }));
                }
            }
        }
    }
    found.sort_by_key(|r| (r.num, r.generation));
    found.dedup();
    found
}

/// Redraws the ZapfDingbats marks of every widget appearance as paths and drops the font from
/// the appearance's resources, so it needs no font program (PDF/A, 6.2.11.4). Returns how many
/// appearance streams were rewritten.
pub fn dingbats_to_paths(doc: &mut Document) -> usize {
    let mut done = 0;
    for at in widget_appearances(doc) {
        let Object::Stream(stream) = (*doc.get(at)).clone() else { continue };
        let Some(resources) = stream.dict.get(b"Resources").map(|r| doc.resolve(r)).and_then(|r| r.as_dict().cloned()) else { continue };
        let names = dingbat_names(doc, &resources);
        if names.is_empty() {
            continue;
        }
        let Ok(data) = stream.decoded_within(8 << 20) else { continue };
        let parsed = parse(&data);
        if parsed.skipped > 0 {
            continue;
        }
        let Some(ops) = redrawn(&parsed.ops, &names) else { continue };
        let mut fonts = resources.get(b"Font").map(|f| doc.resolve(f)).and_then(|f| f.as_dict().cloned()).unwrap_or_default();
        for name in &names {
            fonts.remove(name);
        }
        let mut resources = resources;
        if fonts.iter().next().is_none() {
            resources.remove(b"Font");
        } else {
            resources.set(b"Font".to_vec(), Object::Dict(fonts));
        }
        let mut dict = stream.dict.clone();
        dict.set(b"Resources".to_vec(), Object::Dict(resources));
        let rewritten = Stream::flate(dict, &serialize_ops(&ops));
        if doc.set_existing(at, Object::Stream(rewritten)).is_ok() {
            done += 1;
        }
    }
    done
}
