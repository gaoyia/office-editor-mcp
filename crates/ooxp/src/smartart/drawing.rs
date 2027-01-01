//! 按布局 uniqueId 和可见点写出 diagram drawing 缓存。几何求可辨认，不宣称与 Office 逐像素一致。

use crate::error::Error;
use crate::opc::{
    rel_target, resolve_rel_target, ContentTypes, Package, Relationship, Relationships,
};
use crate::xml::{self, Element, Node};

use super::parts::{collect_drawing_caches, drop_drawing_caches};
use super::{layout_tail, paint_family_of, PaintFamily, A_NS, DEFAULT_CX, DEFAULT_CY};

const DSP_NS: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";
const REL_DRAWING: &str = "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing";
const CT_DRAWING: &str = "application/vnd.ms-office.drawingml.diagramDrawing+xml";

struct CacheNode {
    model_id: String,
    parent: Option<String>,
    text: String,
}

/// 从宿主上的 colors 关系读出色板主题槽。解不出时用 accent1。
pub fn colors_accent_of(pkg: &Package, host: &str, frame: &Element) -> String {
    let Some(rid) = super::rel_ids(frame).cs else {
        return "accent1".into();
    };
    let Some(uid) = super::unique_id_of(pkg, host, &rid) else {
        return "accent1".into();
    };
    for n in (1..=6).rev() {
        if uid.contains(&format!("accent{n}")) {
            return format!("accent{n}");
        }
    }
    "accent1".into()
}

/// 插入或改点、改布局之后，按当前数据和布局重写 drawing 缓存。
pub fn rewrite_drawing_cache(
    pkg: &mut Package,
    host: &str,
    data_part: &str,
    unique_id: &str,
    cx: i64,
    cy: i64,
    accent: &str,
) -> Result<(), Error> {
    let Ok(bytes) = pkg.get(data_part) else {
        return Ok(());
    };
    let Ok(doc) = xml::parse(bytes) else {
        return Ok(());
    };
    let nodes = cache_nodes(&doc.root);
    if nodes.is_empty() {
        drop_drawing_caches(pkg, host, data_part)?;
        return Ok(());
    }
    let cx = if cx > 0 { cx } else { DEFAULT_CX };
    let cy = if cy > 0 { cy } else { DEFAULT_CY };
    let accent = if accent.is_empty() { "accent1" } else { accent };
    let xml = build_drawing_xml(unique_id, &nodes, cx, cy, accent);
    let existing = collect_drawing_caches(pkg, host, data_part)?;
    let drawing_part = if let Some(part) = existing.first() {
        part.clone()
    } else {
        next_drawing_part(data_part, pkg)
    };
    pkg.set(&drawing_part, xml.into_bytes())?;
    ensure_drawing_rel(pkg, data_part, &drawing_part)?;
    let mut cts = ContentTypes::from_package(pkg)?;
    cts.set_override(&drawing_part, CT_DRAWING)?;
    cts.write_to(pkg)?;
    Ok(())
}

fn next_drawing_part(data_part: &str, pkg: &Package) -> String {
    if let Some((dir, file)) = data_part.rsplit_once('/') {
        if let Some(rest) = file.strip_prefix("data") {
            let sib = format!("{dir}/drawing{rest}");
            if !pkg.contains(&sib) {
                return sib;
            }
        }
        return pkg.first_free(|n| format!("{dir}/drawing{n}.xml"));
    }
    pkg.first_free(|n| format!("/diagrams/drawing{n}.xml"))
}

fn ensure_drawing_rel(pkg: &mut Package, data_part: &str, drawing_part: &str) -> Result<(), Error> {
    let mut rels = Relationships::from_package(pkg, data_part)?;
    let already = rels.rels.iter().any(|r| {
        r.rel_type.contains("diagramDrawing")
            && resolve_rel_target(data_part, &r.target).ok().as_deref() == Some(drawing_part)
    });
    if already {
        return Ok(());
    }
    let id = rels.next_rid();
    rels.push(Relationship {
        id,
        rel_type: REL_DRAWING.into(),
        target: rel_target(data_part, drawing_part, true),
        target_mode: None,
        extra: Vec::new(),
    });
    rels.write_to(pkg, data_part)?;
    Ok(())
}

fn cache_nodes(root: &Element) -> Vec<CacheNode> {
    let parents = parent_map(root);
    let mut out = Vec::new();
    walk_pts(root, &mut |pt| {
        let typ = pt.attr_local("type").unwrap_or("");
        if typ == "doc" || typ == "pres" || typ == "parTrans" || typ == "sibTrans" {
            return;
        }
        let Some(model_id) = pt.attr_local("modelId") else {
            return;
        };
        let text = pt.child_by_local("t").map(dgm_text).unwrap_or_default();
        let parent = parents.get(model_id).cloned().filter(|p| p != "0");
        out.push(CacheNode {
            model_id: model_id.to_string(),
            parent,
            text,
        });
    });
    out
}

fn walk_pts(el: &Element, f: &mut impl FnMut(&Element)) {
    if el.local_name() == "pt" {
        f(el);
    }
    for child in el.element_children() {
        walk_pts(child, f);
    }
}

fn parent_map(data: &Element) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let Some(lst) = super::find_local(data, "cxnLst") else {
        return map;
    };
    for cxn in lst.element_children() {
        if cxn.local_name() != "cxn" {
            continue;
        }
        let ty = cxn.attr_local("type").unwrap_or("");
        if !ty.is_empty() && ty != "parOf" {
            continue;
        }
        if let (Some(src), Some(dest)) = (cxn.attr_local("srcId"), cxn.attr_local("destId")) {
            map.entry(dest.to_string())
                .or_insert_with(|| src.to_string());
        }
    }
    map
}

fn dgm_text(t: &Element) -> String {
    let mut out = String::new();
    collect_text(t, &mut out);
    out
}

fn collect_text(el: &Element, out: &mut String) {
    if el.local_name() == "t" && el.name.starts_with("a:") {
        for n in &el.children {
            if let Node::Text(s) = n {
                out.push_str(s);
            }
        }
        return;
    }
    if el.local_name() == "br" {
        out.push('\n');
        return;
    }
    for child in el.element_children() {
        collect_text(child, out);
    }
}

fn build_drawing_xml(uid: &str, nodes: &[CacheNode], cx: i64, cy: i64, accent: &str) -> String {
    let boxes = layout_boxes(uid, nodes, cx, cy);
    let ellipse = matches!(
        paint_family_of(uid),
        PaintFamily::Cycle | PaintFamily::Radial
    ) || layout_tail(uid).eq_ignore_ascii_case("cycle2");
    let prst = if ellipse { "ellipse" } else { "roundRect" };
    let mut shapes = String::new();
    for (sp_id, (i, node)) in (2u32..).zip(nodes.iter().enumerate()) {
        let (x, y, w, h) = boxes.get(i).copied().unwrap_or((0, 0, cx / 4, cy / 4));
        let text = xml::escape_text(&node.text);
        shapes.push_str(&format!(
            r#"<dsp:sp modelId="{id}"><dsp:nvSpPr><dsp:cNvPr id="{sp}" name=""/><dsp:cNvSpPr/><dsp:nvPr/></dsp:nvSpPr><dsp:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="{accent}"/></a:solidFill><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></dsp:spPr><dsp:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="zh-CN" sz="2800"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p></dsp:txBody></dsp:sp>"#,
            id = xml::escape_attr(&node.model_id),
            sp = sp_id,
            accent = xml::escape_attr(accent),
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><dsp:drawing xmlns:dsp="{DSP_NS}" xmlns:a="{A_NS}"><dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="1" name=""/><dsp:cNvGrpSpPr/><dsp:nvPr/></dsp:nvGrpSpPr><dsp:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/><a:chOff x="0" y="0"/><a:chExt cx="{cx}" cy="{cy}"/></a:xfrm></dsp:grpSpPr>{shapes}</dsp:spTree></dsp:drawing>"#
    )
}

fn layout_boxes(uid: &str, nodes: &[CacheNode], cx: i64, cy: i64) -> Vec<(i64, i64, i64, i64)> {
    let tail = layout_tail(uid).to_ascii_lowercase();
    if tail == "default" {
        return default_boxes(nodes.len(), cx, cy);
    }
    if tail == "cycle2" || tail.starts_with("cycle") {
        return cycle_boxes(nodes.len(), cx, cy);
    }
    if tail.starts_with("orgchart") || tail.contains("hierarchy") {
        return org_boxes(nodes, cx, cy);
    }
    if tail.starts_with("pyramid") {
        return pyramid_boxes(nodes.len(), cx, cy);
    }
    if tail.starts_with("matrix") {
        return matrix_boxes(nodes.len(), cx, cy);
    }
    if tail.starts_with("process") || tail.starts_with("chevron") || tail.starts_with("hprocess") {
        return process_boxes(nodes.len(), cx, cy);
    }
    match paint_family_of(uid) {
        PaintFamily::Cycle | PaintFamily::Radial => cycle_boxes(nodes.len(), cx, cy),
        PaintFamily::Hierarchy => org_boxes(nodes, cx, cy),
        PaintFamily::Pyramid => pyramid_boxes(nodes.len(), cx, cy),
        PaintFamily::Matrix => matrix_boxes(nodes.len(), cx, cy),
        PaintFamily::ProcessLinear | PaintFamily::ProcessBend => process_boxes(nodes.len(), cx, cy),
        PaintFamily::ListSnake => default_boxes(nodes.len(), cx, cy),
    }
}

fn default_boxes(n: usize, cx: i64, cy: i64) -> Vec<(i64, i64, i64, i64)> {
    let n = n.max(1);
    let cols = ((n as f64).sqrt().ceil() as usize).max(1);
    let rows = n.div_ceil(cols);
    let width_factor = cols as f64 + 0.1 * (cols as f64 - 1.0).max(0.0);
    let height_factor = 0.6 * rows as f64 + 0.1 * (rows as f64 - 1.0).max(0.0);
    let mut node_w = ((cx as f64) / width_factor).min((cy as f64) / height_factor);
    if !node_w.is_finite() || node_w <= 0.0 {
        node_w = (cx as f64 / 4.0).max(1.0);
    }
    let node_h = node_w * 0.6;
    let gap = node_w * 0.1;
    let total_h = rows as f64 * node_h + (rows as f64 - 1.0).max(0.0) * gap;
    let oy = ((cy as f64) - total_h) * 0.5;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let r = i / cols;
        let c = i % cols;
        let row_count = if r + 1 == rows { n - r * cols } else { cols };
        let row_w = row_count as f64 * node_w + (row_count as f64 - 1.0).max(0.0) * gap;
        let ox = ((cx as f64) - row_w) * 0.5;
        out.push((
            (ox + c as f64 * (node_w + gap)).round() as i64,
            (oy + r as f64 * (node_h + gap)).round() as i64,
            node_w.round() as i64,
            node_h.round() as i64,
        ));
    }
    out
}

fn cycle_boxes(n: usize, cx: i64, cy: i64) -> Vec<(i64, i64, i64, i64)> {
    let n = n.max(1);
    let side = cx.min(cy) as f64;
    let node_d = if n <= 1 {
        (side * 0.42).max(8.0)
    } else {
        let half_chord = (std::f64::consts::PI / n as f64).sin().max(0.15);
        let denom = 0.5 + 0.75 / half_chord;
        (side * 0.5 / denom).max(8.0)
    };
    let radius = if n <= 1 {
        0.0
    } else {
        (1.5 * node_d) / (2.0 * (std::f64::consts::PI / n as f64).sin().max(0.15))
    };
    let ox = cx as f64 * 0.5;
    let oy = cy as f64 * 0.5;
    (0..n)
        .map(|i| {
            let ang =
                -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / (n as f64);
            (
                (ox + radius * ang.cos() - node_d * 0.5).round() as i64,
                (oy + radius * ang.sin() - node_d * 0.5).round() as i64,
                node_d.round() as i64,
                node_d.round() as i64,
            )
        })
        .collect()
}

fn org_boxes(nodes: &[CacheNode], cx: i64, cy: i64) -> Vec<(i64, i64, i64, i64)> {
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let roots: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.parent
                .as_deref()
                .map(|p| !ids.contains(p))
                .unwrap_or(true)
        })
        .map(|(i, _)| i)
        .collect();
    let mut out = vec![(0, 0, cx / 4, cy / 5); nodes.len()];
    if roots.len() == 1 {
        let root = roots[0];
        let kids: Vec<usize> = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.parent.as_deref() == Some(nodes[root].model_id.as_str()))
            .map(|(i, _)| i)
            .collect();
        let rw = cx * 2 / 5;
        let rh = cy / 5;
        out[root] = ((cx - rw) / 2, cy / 8, rw, rh);
        let n = kids.len().max(1) as i64;
        let kw = (cx * 4 / 5) / n;
        let kh = cy / 5;
        for (j, &ki) in kids.iter().enumerate() {
            out[ki] = (
                cx / 10 + j as i64 * kw + kw / 10,
                cy * 5 / 8,
                kw * 8 / 10,
                kh,
            );
        }
        for (i, slot) in out.iter_mut().enumerate() {
            if i != root && !kids.contains(&i) {
                *slot = (cx / 10, cy / 3, cx / 5, cy / 8);
            }
        }
        return out;
    }
    default_boxes(nodes.len(), cx, cy)
}

fn process_boxes(n: usize, cx: i64, cy: i64) -> Vec<(i64, i64, i64, i64)> {
    let n = n.max(1) as i64;
    let gap = cx / (n * 8).max(1);
    let w = ((cx - gap * (n + 1)) / n).max(1);
    let h = (w * 3 / 5).min(cy / 2).max(1);
    let y = (cy - h) / 2;
    (0..n).map(|i| (gap + i * (w + gap), y, w, h)).collect()
}

fn pyramid_boxes(n: usize, cx: i64, cy: i64) -> Vec<(i64, i64, i64, i64)> {
    let n = n.max(1) as i64;
    let h = (cy / n).max(1);
    (0..n)
        .map(|i| {
            let w = cx * (i + 1) / n;
            ((cx - w) / 2, i * h, w.max(1), (h * 9 / 10).max(1))
        })
        .collect()
}

fn matrix_boxes(n: usize, cx: i64, cy: i64) -> Vec<(i64, i64, i64, i64)> {
    let n = n.max(1);
    let cols = 2usize;
    let rows = n.div_ceil(cols).max(1);
    let w = cx / cols as i64;
    let h = cy / rows as i64;
    (0..n)
        .map(|i| {
            let r = (i / cols) as i64;
            let c = (i % cols) as i64;
            (c * w + w / 20, r * h + h / 20, w * 9 / 10, h * 9 / 10)
        })
        .collect()
}
