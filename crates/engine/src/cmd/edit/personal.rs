use super::*;

pub fn text_targets(doc: &Document, ids: &[NodeId]) -> Vec<NodeId> {
    let mut sorted: Vec<_> = ids.iter().copied().filter(|i| doc.node(*i).is_some_and(|n| matches!(n.kind, NodeKind::Text(_)))).collect();
    sorted.sort_by_cached_key(|i| {
        let b = doc.world_bounds(*i).unwrap_or_default();
        ((b.y0 * 100.).round() as i64, (b.x0 * 100.).round() as i64, i.0)
    });
    sorted.dedup();
    sorted
}

pub(super) fn fill(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "text.fillRows";
    let ids = text_targets(s.doc()?, &req_targets(cmd, s, p)?);
    let rows: Vec<String> = serde_json::from_value(p["rows"].clone()).map_err(|_| bad(cmd, "Expected an array of lines"))?;
    if rows.len() != ids.len() || rows.is_empty() {
        return Err(bad(cmd, "行数必须等于文本图层数 / Check row count"));
    }
    let doc = s.doc_mut()?;
    let before = super::super::styles::bound_before(doc, &ids);
    for (id, row) in ids.iter().zip(rows) {
        if doc.get(*id)?.locked {
            return Err(bad(cmd, "Locked layer"));
        }
        let mut map = Map::new();
        map.insert("characters".into(), Value::String(row));
        super::super::props::apply(cmd, doc, *id, &map)?;
    }
    super::super::styles::detach_edited(doc, &before);
    Ok(json!({"ids":ids}))
}

pub type Grid = [[f64; 2]; 9];
pub fn unit_grid() -> Grid {
    std::array::from_fn(|i| [(i % 3) as f64 / 2., (i / 3) as f64 / 2.])
}

/// Map the unit square using a projective quad or a piecewise bilinear mesh.
pub fn map_grid(grid: &Grid, mode: &str, u: f64, v: f64) -> [f64; 2] {
    let (k, step, x, y) = if mode == "mesh" {
        let col = usize::from(u >= 0.5);
        let row = usize::from(v >= 0.5);
        (row * 3 + col, 1, u * 2. - col as f64, v * 2. - row as f64)
    } else {
        (0, 2, u, v)
    };
    let (a, b, c, d) = (grid[k], grid[k + step], grid[k + step * 3], grid[k + step * 4]);
    if mode == "perspective" {
        let dx = b[0] - d[0];
        let dy = b[1] - d[1];
        let ex = c[0] - d[0];
        let ey = c[1] - d[1];
        let sx = a[0] - b[0] - c[0] + d[0];
        let sy = a[1] - b[1] - c[1] + d[1];
        let det = dx * ey - dy * ex;
        if det.abs() < 1e-8 {
            return [0.; 2];
        }
        let g = (sx * ey - sy * ex) / det;
        let h = (dx * sy - dy * sx) / det;
        let w = 1. + g * x + h * y;
        if w <= 1e-6 {
            return [0.; 2];
        }
        return std::array::from_fn(|i| (a[i] * (1. - x - y) + b[i] * (1. + g) * x + c[i] * (1. + h) * y) / w);
    }
    std::array::from_fn(|i| (a[i] * (1. - x) + b[i] * x) * (1. - y) + (c[i] * (1. - x) + d[i] * x) * y)
}

pub fn shear(x: f64, y: f64) -> Affine {
    let (a, b) = (x.to_radians().tan(), y.to_radians().tan());
    Affine::new([1., b, a, 1. + a * b, 0., 0.])
}

pub fn without_strokes(doc: &Document, ids: &[NodeId]) -> Document {
    let mut tmp = doc.clone();
    for &id in ids {
        for child in doc.subtree(id) {
            if let Some(n) = tmp.node_mut(child) {
                n.strokes.clear();
            }
        }
    }
    tmp
}
pub(super) fn transform(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "object.deform";
    let mut ids = roots(s.doc()?, &req_targets(cmd, s, p)?);
    let mode = p["mode"].as_str().unwrap_or("skew");
    let copy = p["copy"].as_bool().unwrap_or(mode != "skew");
    if ids.is_empty() || ids.iter().any(|i| s.doc().ok().and_then(|d| d.node(*i)).is_none_or(|n| n.locked || n.is_page())) {
        return Err(bad(cmd, "Select unlocked layers"));
    }
    let include = p["includeStroke"].as_bool().unwrap_or(true);
    if mode == "skew" {
        let x = num_or(p, "x", 0.);
        let y = num_or(p, "y", 0.);
        if x.abs() > 80. || y.abs() > 80. {
            return Err(bad(cmd, "Angles must be within ±80°"));
        }
        if copy {
            duplicate(s, &json!({"ids":ids,"dx":0,"dy":0}))?;
            ids = s.selection();
        }
        let doc = s.doc_mut()?;
        if !include {
            for &id in &ids {
                for child in doc.subtree(id) {
                    doc.get_mut(child)?.strokes.clear();
                }
            }
        }
        let b = doc.bounds_of(&ids).ok_or_else(|| bad(cmd, "No bounds"))?;
        let t = Affine::translate(b.center().to_vec2());
        let mat = t * shear(x, y) * t.inverse();
        for id in &ids {
            let world = mat * doc.world_transform(*id);
            doc.set_world_transform(*id, world)?;
        }
        return Ok(json!({"ids":ids}));
    }
    if !matches!(mode, "free" | "perspective" | "mesh") || ids.len() != 1 {
        return Err(bad(cmd, "Choose a single layer for this warp"));
    }
    let grid: Grid = serde_json::from_value(p["grid"].clone()).map_err(|_| bad(cmd, "Expected 3 × 3 grid"))?;
    if grid.iter().flatten().any(|n| !(-1.0..=2.0).contains(n)) {
        return Err(bad(cmd, "Control point out of bounds"));
    }
    let doc = s.doc()?;
    let reduced;
    let doc = if include {
        doc
    } else {
        reduced = without_strokes(doc, &ids);
        &reduced
    };
    let id = ids[0];
    let n = doc.get(id)?;
    let parent = n.parent.ok_or_else(|| bad(cmd, "Missing parent"))?;
    let index = doc.index_in_parent(id);
    let name = n.name.clone();
    let b = figcraft_render::export_bounds(doc, id).ok_or_else(|| bad(cmd, "No bounds"))?;
    let pts = if mode == "mesh" { vec![0, 1, 2, 3, 4, 5, 6, 7, 8] } else { vec![0, 2, 6, 8] };
    let min = |axis: usize| pts.iter().map(|&i| grid[i][axis]).fold(f64::INFINITY, f64::min);
    let max = |axis: usize| pts.iter().map(|&i| grid[i][axis]).fold(f64::NEG_INFINITY, f64::max);
    let (ox, oy) = (min(0), min(1));
    let (w, h) = ((max(0) - ox) * b.width(), (max(1) - oy) * b.height());
    let scale = 2_f64.min(4096. / w.max(h).max(b.width()).max(b.height()));
    if !(scale > 0. && w * scale >= 1. && h * scale >= 1.) {
        return Err(bad(cmd, "Degenerate warp"));
    }
    let src = figcraft_render::render_area(doc, &ids, b, scale).ok_or_else(|| bad(cmd, "Render failed"))?;
    let mut dst = figcraft_render::Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).ok_or_else(|| bad(cmd, "Image too large"))?;
    let (dw, dh) = (dst.width() as usize, dst.height() as usize);
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    // Tessellate the mapping, then sample source pixels by inverse barycentric coordinates.
    let steps = 48;
    let vertex = |i: usize, j: usize| {
        let (u, v) = (i as f64 / steps as f64, j as f64 / steps as f64);
        let [x, y] = map_grid(&grid, mode, u, v);
        [(x - ox) * b.width() * scale, (y - oy) * b.height() * scale, u * sw as f64, v * sh as f64]
    };
    for j in 0..steps {
        for i in 0..steps {
            let a = vertex(i, j);
            let c = vertex(i + 1, j + 1);
            for (b, c) in [(vertex(i + 1, j), c), (c, vertex(i, j + 1))] {
                let det = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                if det <= 1e-10 {
                    return Err(bad(cmd, "控制点不能交叉 / Folded grid"));
                }
                for y in a[1].min(b[1]).min(c[1]) as usize..(a[1].max(b[1]).max(c[1]).ceil() as usize).min(dh) {
                    for x in a[0].min(b[0]).min(c[0]) as usize..(a[0].max(b[0]).max(c[0]).ceil() as usize).min(dw) {
                        let (px, py) = (x as f64 + 0.5 - a[0], y as f64 + 0.5 - a[1]);
                        let u = (px * (c[1] - a[1]) - py * (c[0] - a[0])) / det;
                        let v = (py * (b[0] - a[0]) - px * (b[1] - a[1])) / det;
                        if u.min(v) < -1e-8 || u + v > 1.00000001 {
                            continue;
                        }
                        let sample = |k: usize| a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k]) - 0.5;
                        let (sx, sy) = (sample(2).clamp(0., (sw - 1) as f64), sample(3).clamp(0., (sh - 1) as f64));
                        let (x0, y0) = (sx as usize, sy as usize);
                        let (fx, fy) = (sx.fract(), sy.fract());
                        for channel in 0..4 {
                            let at = |i: usize, j: usize| src.data()[(j.min(sh - 1) * sw + i.min(sw - 1)) * 4 + channel] as f64;
                            dst.data_mut()[(y * dw + x) * 4 + channel] = ((at(x0, y0) * (1. - fx) + at(x0 + 1, y0) * fx) * (1. - fy)
                                + (at(x0, y0 + 1) * (1. - fx) + at(x0 + 1, y0 + 1) * fx) * fy)
                                .round() as u8;
                        }
                    }
                }
            }
        }
    }
    let png = figcraft_render::encode_png(&dst).map_err(EngineError::Other)?;
    let doc = s.doc_mut()?;
    let (hash, _, _) = figcraft_format::add_image(doc, png).map_err(|e| EngineError::Other(e.to_string()))?;
    let rid = doc.alloc_id();
    let mut r = Node::new(rid, NodeKind::Rectangle, name, w, h);
    r.transform = doc.world_transform(parent).inverse() * Affine::translate((b.x0 + ox * b.width(), b.y0 + oy * b.height()));
    r.fills = vec![figcraft_color::Paint::image(hash, figcraft_color::ImageScaleMode::Fill)];
    doc.insert(r, parent, index.map(|i| i + 1))?;
    if !copy {
        doc.remove(id)?;
    }
    s.set_selection(vec![rid]);
    Ok(json!({"ids":[rid]}))
}
